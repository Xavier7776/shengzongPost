use super::*;

pub fn int(args: &Value, i: usize) -> Result<i32> {
    args[i]
        .as_i64()
        .and_then(|n| i32::try_from(n).ok())
        .filter(|n| *n > 0)
        .ok_or(Failure(StatusCode::BAD_REQUEST, "参数错误"))
}
pub async fn execute(pool: &PgPool, op: &str, a: &Value) -> Result<Value> {
    let id = || int(a, 0);
    let slug = || a[0].as_str().ok_or_else(missing);
    let sql=match op{
        "getUserBookmarks"=>"SELECT p.id,p.slug,p.title,p.excerpt,p.tags,p.published,p.created_at,p.updated_at FROM bookmarks b JOIN posts p ON p.slug=b.post_slug WHERE b.user_id=$1 AND p.published ORDER BY b.created_at DESC",
        "getUserLikedPosts"=>"SELECT p.id,p.slug,p.title,p.excerpt,p.tags,p.published,p.created_at,p.updated_at,p.cover_image,p.author_id,u.name author_name FROM post_reactions r JOIN posts p ON p.slug=r.post_slug LEFT JOIN users u ON u.id=p.author_id WHERE r.user_id=$1 AND r.type='like' AND p.published ORDER BY r.created_at DESC",
        "getPostsByAuthor"=>"SELECT p.id,p.slug,p.title,p.excerpt,p.tags,p.published,p.created_at,p.updated_at,p.cover_image,p.author_id,u.name author_name,u.avatar author_avatar FROM posts p LEFT JOIN users u ON u.id=p.author_id WHERE p.author_id=$1 AND p.published ORDER BY p.created_at DESC",
        "getFollowers"|"getFollowing"=>{
            let (me,other)=if op=="getFollowing"{("follower_id","following_id")}else{("following_id","follower_id")};
            let query=format!("SELECT to_jsonb(s)||jsonb_build_object('isMutual',is_mutual) FROM (SELECT u.id,u.name,u.avatar,u.bio,
              EXISTS(SELECT 1 FROM follows r WHERE r.{other}=$1 AND r.{me}=u.id) is_mutual FROM follows f JOIN users u ON u.id=f.{other}
              WHERE f.{me}=$1 ORDER BY f.created_at DESC) s");
            return Ok(Value::Array(sqlx::query_scalar(&query).bind(id()?).fetch_all(pool).await?))
        }
        "getFollowCounts"=>return Ok(sqlx::query_scalar("SELECT jsonb_build_object('following',(SELECT count(*) FROM follows WHERE follower_id=$1),'followers',(SELECT count(*) FROM follows WHERE following_id=$1))").bind(id()?).fetch_one(pool).await?),
        "getFollowStatus"|"toggleFollow"=>{
            let (who,target)=(id()?,int(a,1)?);
            let mut tx=pool.begin().await?;
            if op=="toggleFollow"{
                let locked:Vec<i32>=sqlx::query_scalar("SELECT id FROM users WHERE id IN($1,$2) ORDER BY id FOR UPDATE").bind(who).bind(target).fetch_all(&mut *tx).await?;
                if locked.len()!=2{return Err(missing())}
                let removed=sqlx::query("DELETE FROM follows WHERE follower_id=$1 AND following_id=$2").bind(who).bind(target).execute(&mut *tx).await?;
                if removed.rows_affected()==0{
                    sqlx::query("INSERT INTO follows(follower_id,following_id) VALUES($1,$2)").bind(who).bind(target).execute(&mut *tx).await?;
                }
            }
            let (fwd,back):(bool,bool)=sqlx::query_as("SELECT EXISTS(SELECT 1 FROM follows WHERE follower_id=$1 AND following_id=$2),EXISTS(SELECT 1 FROM follows WHERE follower_id=$2 AND following_id=$1)").bind(who).bind(target).fetch_one(&mut *tx).await?;
            tx.commit().await?;
            return Ok(json!({"isFollowing":fwd,"isMutual":fwd&&back}))
        }
        "isBookmarked"=>return Ok(json!(sqlx::query_scalar::<_,bool>("SELECT EXISTS(SELECT 1 FROM bookmarks WHERE post_slug=$1 AND user_id=$2)").bind(slug()?).bind(int(a,1)?).fetch_one(pool).await?)),
        "getPostReactions"=>return Ok(sqlx::query_scalar("SELECT jsonb_build_object('likes',count(*) FILTER(WHERE type='like'),'dislikes',count(*) FILTER(WHERE type='dislike'),'userReaction',max(type) FILTER(WHERE user_id=$2)) FROM post_reactions WHERE post_slug=$1").bind(slug()?).bind(a[1].as_i64()).fetch_one(pool).await?),
        "toggleBookmark"|"toggleReaction"=>return toggle(pool,int(a,1)?,slug()?,a[2].as_str()).await,
        _=>return Err(missing())
    };
    Ok(Value::Array(
        sqlx::query_scalar(&format!("SELECT to_jsonb(p) FROM ({sql}) p"))
            .bind(id()?)
            .fetch_all(pool)
            .await?,
    ))
}
// Serialize all point changes for an account. Each article earns its award
// once, and removing the interaction reverses that award at most once.
async fn toggle(pool: &PgPool, owner: i32, slug: &str, reaction: Option<&str>) -> Result<Value> {
    let mut tx = pool.begin().await?;
    sqlx::query("SELECT id FROM users WHERE id=$1 FOR UPDATE")
        .bind(owner)
        .fetch_one(&mut *tx)
        .await?;
    sqlx::query("SELECT slug FROM posts WHERE slug=$1 AND published FOR SHARE")
        .bind(slug)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(Failure(StatusCode::NOT_FOUND, "文章不存在"))?;
    let (active, credit, debit) = if let Some(kind) = reaction {
        let r =
            sqlx::query("DELETE FROM post_reactions WHERE post_slug=$1 AND user_id=$2 AND type=$3")
                .bind(slug)
                .bind(owner)
                .bind(kind)
                .execute(&mut *tx)
                .await?;
        if r.rows_affected() == 0 {
            sqlx::query("INSERT INTO post_reactions(post_slug,user_id,type) VALUES($1,$2,$3) ON CONFLICT(post_slug,user_id) DO UPDATE SET type=excluded.type").bind(slug).bind(owner).bind(kind).execute(&mut *tx).await?;
        }
        (
            r.rows_affected() == 0 && kind == "like",
            "like_post",
            "unlike_post",
        )
    } else {
        let r = sqlx::query("DELETE FROM bookmarks WHERE post_slug=$1 AND user_id=$2")
            .bind(slug)
            .bind(owner)
            .execute(&mut *tx)
            .await?;
        if r.rows_affected() == 0 {
            sqlx::query("INSERT INTO bookmarks(post_slug,user_id) VALUES($1,$2)")
                .bind(slug)
                .bind(owner)
                .execute(&mut *tx)
                .await?;
        }
        (r.rows_affected() == 0, "bookmark_post", "unbookmark_post")
    };
    let (earned,reversed):(bool,bool)=sqlx::query_as("SELECT count(*) FILTER(WHERE reason=$3)>0,count(*) FILTER(WHERE reason=$4)>0 FROM point_transactions WHERE user_id=$1 AND ref_slug=$2")
        .bind(owner).bind(slug).bind(credit).bind(debit).fetch_one(&mut *tx).await?;
    if active && !earned || !active && earned && !reversed {
        sqlx::query(
            "WITH previous AS (SELECT points FROM users WHERE id=$1),
          changed AS (UPDATE users SET points=greatest(points+$2,0) WHERE id=$1 RETURNING points)
          INSERT INTO point_transactions(user_id,amount,reason,ref_slug)
          SELECT $1,changed.points-previous.points,$3,$4 FROM changed,previous",
        )
        .bind(owner)
        .bind(if active { 1 } else { -1 })
        .bind(if active { credit } else { debit })
        .bind(slug)
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;
    Ok(json!(active))
}
