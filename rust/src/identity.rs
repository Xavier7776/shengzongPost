//! Account lifecycle policy. The host only supplies outcomes, lengths and
//! session state. Passwords, codes, hashes and tokens never cross this boundary.
use crate::Reply;
use serde_json::{Value, json};

fn error(status: u16, msg: &str) -> Value {
    json!({"status":status,"body":{"error":msg}})
}
fn done() -> Value {
    json!({"status":200,"body":{"ok":true}})
}

pub fn registration(d: &Value) -> Reply {
    let name = d["name"]
        .as_str()
        .map(crate::notebook::trim)
        .unwrap_or_default();
    Ok(
        if d["emailValid"] != true || !(1..=60).contains(&name.encode_utf16().count()) {
            error(400, "请输入有效邮箱及昵称")
        } else if d["passwordValid"] != true {
            error(400, "密码需为 12–72 字符，且 UTF-8 不超过 72 字节")
        } else if d["allowed"] == false {
            let mut e = error(429, "请求太频繁，请稍后再试");
            e["retry"] = json!(3600);
            e
        } else if d["exists"] == true {
            error(409, "该邮箱已注册")
        } else if d["exists"] == false && d["allowed"] == true {
            json!({"action":"create","name":name,"expires":86400000})
        } else {
            json!({"action":"check"})
        },
    )
}

pub fn verify(d: &Value) -> Reply {
    let status = if d["valid"] != true {
        "invalid"
    } else if d["found"].is_null() {
        return Ok(json!("lookup"));
    } else if d["found"] != true {
        "expired"
    } else if d["verified"] == true {
        "already"
    } else if d["committed"].is_null() {
        return Ok(json!("confirm"));
    } else if d["committed"] == true {
        "success"
    } else {
        "expired"
    };
    Ok(json!(status))
}

pub fn password(d: &Value) -> Reply {
    let reset = d["mode"] == "reset";
    let verify = d["verify"] == true;
    if !reset {
        if d["actor"].is_null() {
            return Ok(error(401, "请先登录"));
        }
        if !d["actor"].as_u64().is_some_and(|i| i > 0) {
            return Ok(error(400, "无法识别用户"));
        }
    }
    if d["stage"] == "session" {
        return Ok(json!({"action":"read"}));
    }
    if (verify && (d["codeValid"] != true || d["passwordValid"] != true))
        || (reset && d["emailValid"] != true)
    {
        return Ok(error(
            400,
            match (reset, verify) {
                (true, false) => "请输入有效邮箱",
                (true, true) => "邮箱、六位验证码或新密码无效（密码至少 12 位）",
                _ => "验证码或新密码不符合要求（密码至少 12 位）",
            },
        ));
    }
    let (scope, limited, seconds) = match (reset, verify) {
        (true, false) => ("forgot-send", "操作太频繁，请稍后再试", 3600),
        (false, false) => ("password-send", "发送过于频繁，请稍后再试", 3600),
        (true, true) => ("forgot-verify", "验证次数过多，请稍后重试", 1800),
        (false, true) => ("password-verify", "验证次数过多，请稍后重试", 1800),
    };
    if d["allowed"].is_null() {
        return Ok(json!({"action":"quota","scope":scope}));
    }
    if d["allowed"] != true {
        let mut e = error(429, limited);
        e["retry"] = json!(seconds);
        return Ok(e);
    }
    if verify {
        return Ok(if d["found"] != true {
            error(400, "验证码无效或已过期")
        } else if d["committed"].is_null() {
            json!({"action":"update"})
        } else if d["committed"] == true {
            done()
        } else {
            error(400, "验证码已使用、过期或密码已更新")
        });
    }
    if !reset && d["found"] != true {
        return Ok(error(404, "用户不存在"));
    }
    if !reset && d["local"] != true {
        return Ok(error(400, "第三方登录账号无法修改密码"));
    }
    if d["found"] == true && d["local"] == true && d["sent"].is_null() {
        return Ok(json!({"action":"send","expires":600000}));
    }
    if !reset && d["sent"] == false {
        return Ok(error(500, "邮件发送失败，请稍后再试"));
    }
    // Missing accounts and OAuth users receive the same reset response.
    Ok(json!({"action":"masked"}))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn session_and_quota_precede_changes() {
        assert_eq!(
            password(&json!({"stage":"session","mode":"change"})).unwrap()["status"],
            401
        );
        let mut s = json!({"mode":"reset","verify":true,"emailValid":true,"codeValid":true,"passwordValid":true});
        assert_eq!(password(&s).unwrap()["scope"], "forgot-verify");
        s["allowed"] = json!(false);
        assert_eq!(password(&s).unwrap()["retry"], 1800);
        s["allowed"] = json!(true);
        s["found"] = json!(true);
        assert_eq!(password(&s).unwrap()["action"], "update");
        s["committed"] = json!(false);
        assert_eq!(password(&s).unwrap()["status"], 400);
    }
    #[test]
    fn verification_requires_consumed_token() {
        assert_eq!(
            verify(&json!({"valid":true,"found":true,"committed":false})).unwrap(),
            "expired"
        );
        assert_eq!(
            verify(&json!({"valid":true,"found":true,"committed":true})).unwrap(),
            "success"
        );
    }
}

/// Auth providers still verify credentials, signatures and database bindings.
/// The decision module receives only the result of each comparison.
pub fn session(d: &Value) -> Reply {
    let valid = match d["operation"].as_str() {
        Some("credentials") => d["passwordMatches"] == true && d["verified"] == true,
        Some("provider") => {
            d["github"] == false
                || d["github"] == true && d["configured"] == true && d["loginMatches"] == true
        }
        Some("refresh") => {
            d["emailMatches"] == true
                && d["versionMatches"] == true
                && (d["github"] == false || d["github"] == true && d["administrator"] == true)
        }
        _ => false,
    };
    Ok(json!(valid))
}

#[test]
fn refresh_rejects_revoked_role_and_changed_password() {
    let mut data = json!({"operation":"refresh","github":true,"administrator":false,"emailMatches":true,"versionMatches":true});
    assert_eq!(session(&data).unwrap(), false);
    data["administrator"] = json!(true);
    assert_eq!(session(&data).unwrap(), true);
    data["versionMatches"] = json!(false);
    assert_eq!(session(&data).unwrap(), false);
}
