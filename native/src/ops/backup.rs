//! Keep pg_dump and OpenSSL as separate processes with a direct pipe.
//! No passwords in arguments, no plaintext archive on disk, no tool stderr in logs.
use super::*;
use percent_encoding::percent_decode_str;
use sha2::{Digest, Sha256};
use std::{
    io::{Read, Write},
    process::{Child, Command, Stdio},
    thread,
    time::Instant,
};
use zeroize::Zeroizing;

const LIMIT: usize = 256 * 1024 * 1024;
const TIMEOUT: Duration = Duration::from_secs(1200);
fn required(k: &str) -> Job<String> {
    env::var(k)
        .ok()
        .filter(|s| !s.is_empty())
        .ok_or("缺少备份工具或数据库配置".into())
}
fn openssl() -> String {
    env::var("OPENSSL_PATH").unwrap_or_else(|_| "openssl".into())
}
fn command(bin: &str) -> Command {
    let mut c = Command::new(bin);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x08000000);
    }
    c.stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    c
}
struct Process(Child);
impl Drop for Process {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}
impl Process {
    fn start(cmd: &mut Command) -> Job<Self> {
        Ok(Self(cmd.spawn()?))
    }
    fn wait(&mut self, timeout: Duration) -> Job<()> {
        let start = Instant::now();
        loop {
            if let Some(s) = self.0.try_wait()? {
                return if s.success() {
                    Ok(())
                } else {
                    Err("备份工具执行失败".into())
                };
            }
            if start.elapsed() >= timeout {
                return Err("备份工具超时".into());
            }
            thread::sleep(Duration::from_millis(20));
        }
    }
    fn pipe(&mut self) -> Job<Stdio> {
        Ok(self.0.stdout.take().ok_or("没有可用的输出管道")?.into())
    }
    fn read(&mut self, limit: usize, timeout: Duration) -> Job<Zeroizing<Vec<u8>>> {
        let stdout = self.0.stdout.take().ok_or("没有可用的输出管道")?;
        let reader = thread::spawn(move || {
            let mut bytes = Zeroizing::new(Vec::new());
            stdout
                .take((limit + 1) as u64)
                .read_to_end(&mut bytes)
                .map(|_| bytes)
        });
        self.wait(timeout)?;
        let data = reader.join().map_err(|_| "读取失败")??;
        if data.len() > limit {
            return Err("恢复文件超过内存限制".into());
        }
        Ok(data)
    }
}
fn info(bin: &str, args: &[&str]) -> Job<String> {
    let out = Process::start(command(bin).args(args).stdout(Stdio::piped()))?
        .read(128 * 1024, Duration::from_secs(10))?;
    Ok(std::str::from_utf8(&out)?.trim().to_owned())
}
fn certificate(cert: &str) -> Job<String> {
    let text = info(
        &openssl(),
        &[
            "x509",
            "-in",
            cert,
            "-noout",
            "-text",
            "-dates",
            "-sha256",
            "-fingerprint",
        ],
    )?;
    let line = |k: &str| text.lines().find_map(|l| l.trim().strip_prefix(k));
    let time = |k: &str| -> Job<_> {
        let v = line(k)
            .ok_or("证书日期无效")?
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        Ok(chrono::NaiveDateTime::parse_from_str(&v, "%b %e %T %Y GMT")?.and_utc())
    };
    let now = Utc::now();
    if line("Public Key Algorithm: ") != Some("rsaEncryption")
        || line("Public-Key: (")
            .and_then(|s| s.split_whitespace().next()?.parse::<usize>().ok())
            .unwrap_or(0)
            < 3072
        || time("notBefore=")? > now
        || time("notAfter=")? <= now
    {
        return Err("需要有效的 RSA 3072 位或更长的恢复证书".into());
    }
    Ok(text
        .lines()
        .find_map(|l| l.split_once("Fingerprint=").map(|(_, s)| s.to_owned()))
        .ok_or("证书指纹无效")?)
}
fn postgres(bin: &str, connection: &str, restore: Option<&str>) -> Job<Command> {
    let url = url::Url::parse(connection)?;
    let host = url.host_str().ok_or("缺少数据库主机")?;
    if !matches!(url.scheme(), "postgres" | "postgresql")
        || !host.ends_with(".neon.tech")
        || host.contains("-pooler.")
    {
        return Err("必须使用 Neon 直连地址".into());
    }
    let decode = |s: &str| percent_decode_str(s).decode_utf8().map(|s| s.into_owned());
    let db = decode(url.path().trim_start_matches('/'))?;
    if let Some(approved) = restore
        && (approved != host || db != "m11_backup_restore")
    {
        return Err("仅允许已核实主机上的 m11_backup_restore".into());
    }
    let mut c = command(bin);
    c.env("PGHOST", host)
        .env("PGPORT", url.port().unwrap_or(5432).to_string())
        .env("PGUSER", decode(url.username())?)
        .env("PGPASSWORD", decode(url.password().unwrap_or(""))?)
        .env("PGDATABASE", db)
        .env("PGSSLMODE", "verify-full")
        .env(
            "PGSSLROOTCERT",
            env::var("BACKUP_CA_CERTIFICATE").unwrap_or_else(|_| "system".into()),
        )
        .env("PGCONNECT_TIMEOUT", "20")
        .env(
            "PGOPTIONS",
            if restore.is_none() {
                "-c default_transaction_read_only=on -c statement_timeout=900000"
            } else {
                "-c statement_timeout=900000"
            },
        )
        .env_remove("PGHOSTADDR")
        .env_remove("PGSERVICE")
        .env_remove("PGSERVICEFILE");
    Ok(c)
}
fn encrypt(cert: &str, file: &Path, input: Stdio) -> Job<Process> {
    Process::start(
        command(&openssl())
            .args([
                "cms",
                "-encrypt",
                "-binary",
                "-aes-256-gcm",
                "-outform",
                "DER",
                "-recip",
                cert,
                "-keyopt",
                "rsa_padding_mode:oaep",
                "-keyopt",
                "rsa_oaep_md:sha256",
                "-out",
            ])
            .arg(file)
            .stdin(input),
    )
}
fn decrypt(file: &Path) -> Job<Zeroizing<Vec<u8>>> {
    let mut c = command(&openssl());
    c.args(["cms", "-decrypt", "-binary", "-inform", "DER", "-in"])
        .arg(file)
        .arg("-inkey");
    let mut provider = None;
    if let Ok(key) = required("BACKUP_PORTABLE_KEY") {
        c.arg(key);
    } else if let Ok(dir) = required("BACKUP_KEY_DIRECTORY") {
        let script =
            env::var("BACKUP_KEY_SCRIPT").unwrap_or_else(|_| "scripts/backup-key.ps1".into());
        let mut p = Process::start(
            command("pwsh")
                .args([
                    "-NoProfile",
                    "-NonInteractive",
                    "-File",
                    &script,
                    "-Mode",
                    "ReadPassphrase",
                    "-KeyDirectory",
                    &dir,
                ])
                .stdout(Stdio::piped()),
        )?;
        c.arg(Path::new(&dir).join("recovery-private-encrypted.pem"))
            .args(["-passin", "stdin"])
            .stdin(p.pipe()?);
        provider = Some(p);
    } else {
        c.arg("scripts/recovery-private.pem");
    }
    let data = Process::start(c.stdout(Stdio::piped()))?.read(LIMIT, TIMEOUT)?;
    if let Some(mut p) = provider {
        p.wait(Duration::from_secs(10))?
    }
    if !data.starts_with(b"PGDMP") {
        return Err("无效的 PostgreSQL 归档".into());
    }
    Ok(data)
}
fn write_json(file: &Path, v: &Value) -> Job<()> {
    let mut f = fs::File::create_new(file)?;
    f.write_all(&serde_json::to_vec_pretty(v)?)?;
    f.sync_all()?;
    Ok(())
}
fn timestamp() -> String {
    Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true)
}
fn export() -> Job<Value> {
    let dump = required("PG_DUMP_PATH")?;
    let cert = required("BACKUP_CERTIFICATE")?;
    let dir = std::path::PathBuf::from(required("BACKUP_DIRECTORY")?);
    fs::create_dir_all(&dir)?;
    if fs::symlink_metadata(&dir)?.is_symlink() {
        return Err("备份目录不能是符号链接".into());
    }
    let hash = certificate(&cert)?;
    let started = timestamp();
    let mut id = crate::session::random::<16>().map_err(|e| e.1)?;
    id[6] = id[6] & 15 | 64;
    id[8] = id[8] & 63 | 128;
    let hex = format!("{:032x}", u128::from_be_bytes(id));
    let run = format!(
        "{}-{}-{}-{}-{}-{}",
        started.replace([':', '.'], "-"),
        &hex[..8],
        &hex[8..12],
        &hex[12..16],
        &hex[16..20],
        &hex[20..]
    );
    let partial = dir.join(format!("{run}.partial"));
    let name = format!("{run}.cms");
    let snapshot = env::var("BACKUP_SNAPSHOT").ok().filter(|v| !v.is_empty());
    let attempt = || -> Job<Value> {
        let mut c = postgres(&dump, &required("BACKUP_DATABASE_URL")?, None)?;
        c.args([
            "--format=custom",
            "--no-owner",
            "--no-acl",
            "--no-password",
            "--lock-wait-timeout=5s",
        ]);
        if let Some(s) = &snapshot {
            c.arg(format!("--snapshot={s}"));
        }
        let mut source = Process::start(c.stdout(Stdio::piped()))?;
        let mut sink = encrypt(&cert, &partial, source.pipe()?)?;
        source.wait(TIMEOUT)?;
        sink.wait(TIMEOUT)?;
        let mut hasher = Sha256::new();
        let bytes = std::io::copy(&mut fs::File::open(&partial)?, &mut hasher)?;
        if bytes < 100 {
            return Err("归档为空".into());
        }
        let tools =
            json!({"pgDump":info(&dump,&["--version"])?,"openssl":info(&openssl(),&["version"])?});
        let manifest = json!({"run":run,"started":started,"completed":timestamp(),"status":"success","file":name,"bytes":bytes,"sha256":format!("{:x}",hasher.finalize()),"certificateSha256":hash,"encryption":"CMS AES-256-GCM / RSA-OAEP-SHA256","scope":"one database; no cluster roles/ACL/owner","snapshot":snapshot,"tools":tools});
        fs::rename(&partial, dir.join(&name))?;
        write_json(&dir.join(format!("{run}.json")), &manifest)?;
        Ok(manifest)
    };
    attempt().map_err(|_| {
        let _ = fs::remove_file(&partial);
        let failure = json!({"run":run, "started":started, "failed":timestamp(), "status":"failed",
            "reason":"export or encryption failed; earlier successful backups preserved"});
        let _ = write_json(&dir.join(format!("{run}.failed.json")), &failure);
        "备份失败，原有备份未覆盖".into()
    })
}
fn send(mut p: Process, data: Zeroizing<Vec<u8>>) -> Job<()> {
    let mut stdin = p.0.stdin.take().ok_or("缺少输入流")?;
    let writer = thread::spawn(move || stdin.write_all(&data));
    p.wait(TIMEOUT)?;
    writer.join().map_err(|_| "写入失败")??;
    Ok(())
}
fn check() -> Job<Value> {
    let cert = required("BACKUP_CERTIFICATE")?;
    certificate(&cert)?;
    let file = env::temp_dir().join(format!(
        "mindstack-{:x}.cms",
        u128::from_be_bytes(crate::session::random().map_err(|e| e.1)?)
    ));
    let result = (|| -> Job<Value> {
        let mut payload = vec![117; 1024 * 1024];
        payload[..5].copy_from_slice(b"PGDMP");
        send(
            encrypt(&cert, &file, Stdio::piped())?,
            Zeroizing::new(payload.clone()),
        )?;
        if *decrypt(&file)? != payload {
            return Err("备份验证失败".into());
        }
        let mut bad = fs::read(&file)?;
        *bad.last_mut().ok_or("归档为空")? ^= 1;
        fs::write(&file, bad)?;
        if decrypt(&file).is_ok() {
            return Err("损坏归档未被拒绝".into());
        }
        Ok(json!({"roundTrip":true,"corruptRejected":true}))
    })();
    let _ = fs::remove_file(&file);
    result
}
pub(super) fn execute(cmd: &str, args: &[String]) -> Job<Value> {
    match (cmd, args) {
        ("db:backup", []) => export(),
        ("db:check", []) => check(),
        ("db:verify", [file]) => {
            let data = decrypt(Path::new(file))?;
            Ok(
                json!({"authenticated":true,"format":"PGDMP","bytes":data.len(),"requiresDPAPI":env::var_os("BACKUP_PORTABLE_KEY").is_none()&&env::var_os("BACKUP_KEY_DIRECTORY").is_some()}),
            )
        }
        ("db:restore", [file, approved]) => {
            let mut c = postgres(
                &required("PG_RESTORE_PATH")?,
                &required("RESTORE_DATABASE_URL")?,
                Some(approved),
            )?;
            let data = decrypt(Path::new(file))?;
            c.args([
                "--dbname=m11_backup_restore",
                "--no-owner",
                "--no-acl",
                "--single-transaction",
                "--exit-on-error",
                "--no-password",
            ]);
            send(Process::start(c.stdin(Stdio::piped()))?, data)?;
            Ok(json!({"restored":true}))
        }
        _ => Err("备份参数无效".into()),
    }
}
#[test]
fn direct_only() {
    let host = "ep-test.ap-southeast-1.aws.neon.tech";
    let url = format!("postgresql://u:p%40ss@{host}/neondb?sslmode=disable");
    assert!(postgres("pg_dump", &url, None).is_ok());
    assert!(postgres("pg_restore", &url, Some(host)).is_err());
    assert!(
        postgres(
            "pg_restore",
            &url.replace("neondb", "m11_backup_restore"),
            Some("other")
        )
        .is_err()
    );
    assert!(postgres("pg_dump", &url.replace("ep-test", "ep-test-pooler"), None).is_err());
}
