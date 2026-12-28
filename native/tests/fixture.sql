-- Load only after docs/data/neon-public-baseline.sql in a new, disposable test database.
INSERT INTO users(id,name,email,password,role) VALUES (1,'CI fixture','qa@example.invalid','not-a-password','user');
INSERT INTO posts(slug,title,excerpt,content,tags,published,author_id,created_at,view_count)
  SELECT 'rust-'||n,'Rust 迁移随笔 '||n,'接口与界面一致性验证',repeat('<p>中文 programming</p>',32),ARRAY['开发'],true,1,
    '2026-07-12'::date - n,case when n>4 then 110-n else 0 end FROM generate_series(1,97) n;
INSERT INTO posts(slug,title,excerpt,content,tags,published,author_id)
  VALUES ('ci-draft','private-unpublished-title','private-draft','private-text',ARRAY['draft-tag'],false,1),
         ('ci-public','CI public article','Plain 50%_','<p>公开正文</p><script>throw Error(1)</script>',ARRAY['CI'],true,1);
INSERT INTO comments(post_slug,content,status,user_id,user_name)
  VALUES ('rust-1','可见评论','approved',1,'Fixture'),('rust-1','unapproved-comment','pending',1,'Fixture'),
         ('ci-draft','secret-comment','approved',1,'Fixture');
INSERT INTO skills(slug,name,description,source_type,stars,category,source_url,tags) VALUES
  ('skill-qa','Test Skill','local test','github',155,'coding','https://example.org',ARRAY['测试']);
INSERT INTO gallery_images(url,public_id,title,category,description,tags,width,height,likes,sort_order,is_featured)
  SELECT '/study-window.webp','photo-'||i,'风光 '||i,CASE WHEN i%2=0 THEN '自然' ELSE '旅行' END,'测试图库',ARRAY['摄影','照片'],600,400,7,i,false FROM generate_series(1,6) i;
INSERT INTO projects(slug,name,enabled) VALUES ('visible','测试作品',true),('hidden','private-project',false);
UPDATE projects SET content=E'# 项目报告\n\n## 介绍\n\n**技术**\n\n## 特性\n',tech_stack=ARRAY['Rust','SQL','Wasm','CSS'],cover_image='/study-window.webp' WHERE slug='visible';
INSERT INTO github_trending(repo_name,slug,full_name,html_url,period,stars,rank,language,stars_gained)
SELECT p||n,p||n,'site/'||p||n,'https://example.org/'||p||n,p,3000-20*n,n,CASE WHEN n%2=1 THEN 'Rust' ELSE 'Go' END,550-2*n
FROM unnest(ARRAY['daily','weekly','growth']) p CROSS JOIN generate_series(1,6) n;
