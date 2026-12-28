use super::*;
use wasm_bindgen_futures::{JsFuture, spawn_local};
use web_sys::HtmlTextAreaElement;

fn parse(raw: &str) -> Result<Vec<Value>, String> {
    if raw.encode_utf16().count() > 1_500_000 {
        return Err("内容过大，请拆为多个题库。".into());
    }
    let source = raw
        .trim_start_matches('\u{feff}')
        .replace("\r\n", "\n")
        .replace('\r', "\n");
    let sep = if source.lines().next().unwrap_or("").contains('\t') {
        '\t'
    } else {
        ','
    };
    let mut chars = source.trim_end().chars().chain(['\n']).peekable();
    let mut rows = Vec::new();
    let mut row = Vec::new();
    let mut cell = String::new();
    let (mut quoted, mut closed) = (false, false);
    while let Some(ch) = chars.next() {
        if quoted {
            if ch != '"' {
                cell.push(ch)
            } else if chars.peek() == Some(&'"') {
                cell.push('"');
                chars.next();
            } else {
                quoted = false;
                closed = true
            }
        } else if ch == sep || ch == '\n' {
            row.push(cell.trim().to_string());
            cell.clear();
            closed = false;
            if row.len() > 7 {
                return Err(format!(
                    "第 {} 行列数过多，请检查逗号和引号。",
                    rows.len() + 1
                ));
            }
            if ch == '\n' {
                if row.iter().any(|s| !s.is_empty()) {
                    rows.push(std::mem::take(&mut row))
                } else {
                    row.clear()
                }
                if rows.len() > 6 {
                    return Err("当前版本一次最多 5 题，请分批生成。".into());
                }
            }
        } else if closed {
            return Err("引号后的内容格式有误，请重新另存为 CSV UTF-8。".into());
        } else if ch == '"' && cell.is_empty() {
            quoted = true
        } else {
            cell.push(ch)
        }
    }
    if quoted {
        return Err("存在未闭合的双引号，请检查表格。".into());
    }
    if rows
        .first()
        .is_none_or(|r| r != &["题目", "A", "B", "C", "D", "答案", "解析"])
    {
        return Err("请保留模板首行，按题目、A、B、C、D、答案、解析排列。".into());
    }
    if rows.len() < 2 {
        return Err("请在表头下至少添加一道题。".into());
    }
    let mut seen = BTreeSet::new();
    rows.into_iter()
        .skip(1)
        .enumerate()
        .map(|(idx, r)| {
            let problem = |m: &str| format!("第 {} 行{m}", idx + 2);
            if r.len() != 7 || r.iter().any(String::is_empty) {
                return Err(problem("有空白或缺列，请完整填写七列。"));
            }
            if r.iter().any(|s| s.encode_utf16().count() > 3000) {
                return Err(problem("单元格超过 3000 字，请缩短。"));
            }
            if !seen.insert(r[0].clone()) {
                return Err(problem("题目重复，请删除或修改。"));
            }
            if r[1..5].iter().collect::<BTreeSet<_>>().len() != 4 {
                return Err(problem("存在相同选项。"));
            }
            let a = r[5].to_ascii_uppercase();
            if !LETTERS.contains(&a.as_str()) {
                return Err(problem("答案应为 A、B、C 或 D。"));
            }
            Ok(json!({"stem":r[0],"options":r[1..5],"answer":a,"why":r[6]}))
        })
        .collect()
}
const ROLES: [&str; 7] = ["背景", "问题", "行动", "结果", "复盘", "概念", "待核对"];
const TIPS: [&str; 7] = [
    "写明你的职责、项目范围和一项约束，让读者知道你能决定什么。",
    "指出一处真实偏差，交代发现时间、原因和影响。",
    "补上你比较过的方案、取舍理由及责任人，给出具体交付物。",
    "用同一口径的前后数据或验收记录验证成效，不要编造数字。",
    "说清还有什么不足，以及下次会提前在哪一步介入。",
    "将定义换成项目现场的一个决定，指出谁在什么约束下做了什么。",
    "这句话的作用还不明确，试着写出具体对象、动作或结果。",
];
fn chinese(c: &char) -> bool {
    ('\u{4e00}'..='\u{9fa5}').contains(c)
}
fn classify(text: &str, model: &Value) -> usize {
    let s: Vec<_> = text.chars().filter(chinese).collect();
    let mut votes = [0.; 6];
    let mut seen = BTreeSet::new();
    for n in [2, 3] {
        for t in s.windows(n) {
            if !seen.insert(t) {
                continue;
            }
            if let Some(weights) = model[t.iter().collect::<String>()].as_array() {
                for (v, w) in votes.iter_mut().zip(weights) {
                    *v += w.as_f64().unwrap_or_default() * (n - 1) as f64
                }
            }
        }
    }
    let max = votes.iter().copied().fold(0., f64::max);
    if max < 2. || votes.iter().filter(|&&v| v == max).count() != 1 {
        6
    } else {
        votes.iter().position(|&v| v == max).unwrap_or(6)
    }
}
fn numeric(t: &str) -> bool {
    t.char_indices().any(|(idx, c)| {
        c.is_ascii_digit()
            && [
                "天", "次", "人", "小时", "分钟", "万", "%", "％", "秒", "个", "条", "项", "元",
            ]
            .iter()
            .any(|u| t[idx + 1..].trim_start().starts_with(u))
    })
}
fn diagnose(text: &str, topic: &str) -> Result<Markup, String> {
    if text.encode_utf16().count() > 800 || text.chars().filter(chinese).count() < 20 {
        return Err("请至少填写 20 个汉字，总长度不超过 800 字符。".into());
    }
    let model: Value =
        serde_json::from_str(include_str!("../../../../app/exams/roles.json")).unwrap();
    let lines: Vec<_> = text
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect();
    let mut sentences = vec![];
    let mut counts = [0; 7];
    let mut evidence = false;
    for (idx, line) in lines.iter().enumerate() {
        for t in line
            .split(['。', '！', '？', '；'])
            .map(str::trim)
            .filter(|t| !t.is_empty())
        {
            let role = classify(t, &model);
            counts[role] += 1;
            evidence |= role == 3 && numeric(t);
            sentences.push((idx + 1, role, t))
        }
    }
    let mut seen = BTreeSet::new();
    let missing: Vec<_> = topic
        .split(|c: char| c.is_whitespace() || "、，,；;".contains(c))
        .filter(|s| !s.is_empty() && !text.contains(s) && seen.insert(*s))
        .collect();
    Ok(html! {
    section.ms-result tabindex="-1" aria-label="诊断报告"{
    h2{"这篇草稿写到了什么？"}p{(text.chars().filter(|c|!c.is_whitespace()).map(char::len_utf16).sum::<usize>())" 个非空字符 · "(lines.len())" 段 · "(sentences.len())" 句"}
    div.ms-bars{@for i in 0..5{div data-empty=(counts[i]==0){b{(counts[i])}(ROLES[i])}}}
    h3{"优先修改"}ol{
    @if !missing.is_empty(){li{"关键词未原样出现 · "(missing.join("、"))"。如使用近义词，请自行核对是否回应题意。"}}
    @for i in 0..5{@if counts[i]==0{li{(ROLES[i])" · "(TIPS[i])}}}
    @if counts[5]>0{li{"概念 · "(TIPS[5])}}
    @if !evidence{li{"证据 · 未识别到含数字单位的结果句，可引用真实的前后指标或验收材料。"}}
    @if evidence&&counts[5]==0&&!counts[..5].contains(&0)&&missing.is_empty(){li{"串联检查 · 用一句话串起问题、选择和结果，核对每个数字的来源。"}}
    }
    h3{"逐句核对"}p{"模型只推测句子作用。数字和关键词按原文匹配，请结合上下文自行核实。"}
    @for &(idx,role,t) in sentences.iter().take(3){article{strong{"第 "(idx)" 段 · "(ROLES[role])}blockquote{(t)}p{(TIPS[role])}}}
    @if sentences.len()>3{p{"体验版展示前 3 句，结构统计已覆盖本次输入的全文。"}}
    }
    })
}
fn area() -> HtmlTextAreaElement {
    find("#csv,#draft").unwrap().unchecked_into()
}
fn reset() {
    caption("#studio-error", "");
    caption("#exam", "");
    CURRENT.replace(None);
    caption(
        "#size",
        &format!("{} / 800 字符", area().value().encode_utf16().count()),
    )
}
pub(super) fn init() -> Result<(), JsValue> {
    let Some(form) = find("#studio") else {
        return Ok(());
    };
    let sample = form.get_attribute("data-sample").unwrap_or_default();
    listen(&form, "input", |_| reset())?;
    listen(&form, "click", move |e| {
        if let Some(t) = target(&e)
            && matches!(t.id().as_str(), "sample" | "clear")
        {
            let example = t.id() == "sample";
            area().set_value(if example { &sample } else { "" });
            if let Some(k) = input("#keywords") {
                k.set_value(if example { "接口、风险" } else { "" })
            }
            reset()
        }
    })?;
    listen(&form, "change", |e| {
        if let Some(i) = target(&e)
            .filter(|i| i.id() == "csv-file")
            .and_then(|i| i.dyn_into::<HtmlInputElement>().ok())
            && let Some(file) = i.files().and_then(|l| l.get(0))
        {
            i.set_value("");
            if file.size() > 1_500_000. {
                caption("#studio-error", "文件不能超过 1.5 MB");
                return;
            }
            spawn_local(async move {
                if let Ok(v) = JsFuture::from(file.text()).await
                    && let Some(s) = v.as_string()
                    && !s.contains('\u{fffd}')
                {
                    area().set_value(&s);
                    reset()
                } else {
                    caption("#studio-error", "请使用 UTF-8 编码的 CSV。")
                }
            })
        }
    })?;
    listen(&form, "submit", |e| {
        e.prevent_default();
        reset();
        let raw = area().value();
        let result = if let Some(k) = input("#keywords") {
            diagnose(&raw, &k.value())
                .map(|report| find("#exam").unwrap().set_inner_html(&report.into_string()))
        } else {
            parse(&raw)
                .map(|questions| start("builder", questions, input("#bank-name").unwrap().value()))
        };
        if let Err(msg) = result {
            caption("#studio-error", &msg);
            let _ = area().focus();
        } else if let Some(el) = find(".ms-result") {
            let _ = el.unchecked_into::<web_sys::HtmlElement>().focus();
        }
    })
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn validates_table() {
        let head = "\u{feff}题目,A,B,C,D,答案,解析\r\n";
        let row = "\"一,二\",1,2,3,4,b,\"解释\"\"内容\"";
        let v = parse(&format!("{head}{row}")).unwrap();
        assert_eq!(v[0]["answer"], "B");
        assert_eq!(v[0]["why"], "解释\"内容");
        assert!(parse(&format!("{head}{row}\n{row}")).is_err());
        assert!(parse(&format!("{head}x,1,2,2,4,C,why")).is_err());
    }
    #[test]
    fn chinese_report() {
        let data: Value = serde_json::from_str(include_str!("../../../assets/exams.json")).unwrap();
        let report = diagnose(field(&data, "sample"), "接口、风险")
            .unwrap()
            .into_string();
        assert!(
            report.contains("4 段 · 4 句") && report.contains("风险") && report.contains("复盘")
        );
    }
}
