use super::{EvalReport, EvalRow};
use crate::PrufError;

const CSS: &str = r#"<style>
:root {
  color-scheme: light dark;
  --bg: light-dark(#f7f8fa, #101216);
  --surface: light-dark(#fff, #181b21);
  --well: light-dark(#f1f4f7, #13161b);
  --raised: light-dark(#e9edf2, #252a32);
  --line: light-dark(#dce1e8, #30353e);
  --ink: light-dark(#161b24, #f0f2f5);
  --text: light-dark(#364152, #d0d5de);
  --muted: light-dark(#596577, #a2acbb);
  --ok: light-dark(#047653, #54dca9);
  --bad: light-dark(#b4233d, #ff8291);
  --err: light-dark(#915000, #ffc471);
  --blue: light-dark(#335fbc, #96b9ff);
  --mono: ui-monospace, "SFMono-Regular", Menlo, Consolas, monospace;
}
* { box-sizing:border-box }
body { margin:0; padding:clamp(24px,4vw,64px) clamp(16px,4vw,56px);
  background:var(--bg); color:var(--ink); font:14px/1.5 Inter,system-ui,sans-serif;
  font-variant-numeric:tabular-nums; overflow-wrap:anywhere }
main { max-width:1160px; margin:auto }
button,input { color:inherit; font:inherit; border:0; background:none; padding:0; min-width:0 }
button,summary,.overview { cursor:pointer }
button { font-weight:550; font-size:13px; padding:7px 12px; border-radius:6px }
button:hover,.overview:hover { background:var(--raised); color:var(--ink) }
:focus-visible { outline:2px solid var(--blue); outline-offset:2px }
svg { width:16px; height:16px; fill:none; stroke:currentColor; stroke-width:1.8;
  stroke-linecap:round; stroke-linejoin:round; flex:none }
header,.brand,.rate,#theme,.controls,.search,#filters,dt,summary,h2,.check { display:flex; align-items:center; gap:8px }
header { gap:22px }
.brand { font-size:27px; letter-spacing:-1.4px; font-weight:720 }
.brand svg { color:var(--ok); width:30px; height:30px; stroke-width:3.5 }
h1 { margin:0 auto 0 0; font-size:clamp(19px,2vw,24px); font-weight:610; letter-spacing:-.035em; line-height:1.3;
  border-left:1px solid var(--line); padding-left:22px }
.rate { font-size:13px; font-weight:580; white-space:nowrap; color:var(--text); gap:10px }
.ring { width:22px; height:22px; border-radius:50%; background:conic-gradient(var(--ok) var(--rate),var(--line) 0);
  mask:radial-gradient(closest-side, transparent 63%, black 68%) }
#theme,.search,#filters,.stats,.results,article { border:1px solid var(--line); background:var(--surface); border-radius:9px }
#theme { color:var(--text) }
#theme:hover { border-color:var(--muted) }
.stats { display:grid; grid-template-columns:1.35fr repeat(4,1fr); padding:22px 0; margin:28px 0 32px; border-radius:13px }
.stats div { padding:0 clamp(14px,2vw,28px); min-width:0 }
.stats div+div { border-left:1px solid var(--line) }
dt { color:var(--muted); font-weight:510; font-size:13px }
dd { margin:6px 0 0; font-weight:600; letter-spacing:-.035em; font-size:clamp(20px,2.1vw,26px); line-height:1.3 }
.stats div:first-child dd { display:flex; gap:4px 12px; align-items:baseline; flex-wrap:wrap }
dd span { font-size:14px; letter-spacing:0; white-space:nowrap }
.pass { --tone:var(--ok); color:var(--ok) }
.fail { --tone:var(--bad); color:var(--bad) }
.error { --tone:var(--err); color:var(--err) }
.cached { --tone:var(--blue); color:var(--blue) }
.controls { justify-content:space-between; gap:16px; margin-bottom:16px }
.search { flex:1; max-width:400px; padding:0 13px; gap:10px; color:var(--muted) }
input { height:40px; width:100%; color:var(--ink) }
input::placeholder { color:var(--muted) }
#filters { padding:3px; gap:2px; color:var(--muted); flex-wrap:wrap }
#filters span { margin-left:6px; font-size:12px }
[aria-pressed=true] { color:var(--ink); background:var(--raised) }
.results { overflow:hidden; border-radius:13px }
table { border-collapse:collapse; width:100%; text-align:left; table-layout:fixed }
th,td { padding:14px 18px }
th { background:var(--well); color:var(--muted); font-size:13px; font-weight:550; padding-block:11px }
th:first-child { width:33%; padding-left:44px }
th:nth-child(2) { width:23% }
th:nth-child(3) { width:21% }
th:nth-last-child(-n+2),.number { text-align:right }
th:last-child,.number:last-child { padding-right:24px }
td { border-top:1px solid var(--line) }
.overview { font-size:15px }
summary { list-style:none; font-weight:550; gap:10px }
summary::-webkit-details-marker { display:none }
summary svg { color:var(--muted) }
details[open] svg { transform:rotate(90deg); color:var(--ink) }
code { font:13px/1.5 var(--mono); color:var(--text); display:inline-block; background:var(--raised);
  padding:2px 7px; border-radius:5px; max-width:100% }
.pill { display:inline-flex; align-items:center; gap:5px; font-size:12px; font-weight:600; padding:3px 9px;
  border-radius:20px; background:color-mix(in srgb,var(--tone) 11%,transparent) }
.pill svg { width:13px; height:13px; stroke-width:2.4 }
.status { display:flex; gap:6px; flex-wrap:wrap }
tbody:has(details[open]) .overview { background:color-mix(in srgb,var(--blue) 7%,var(--surface)) }
tbody:not(:has(details[open])) .drawer { display:none }
.drawer td { padding:22px 26px; background:var(--well) }
.inspector { display:grid; grid-template-columns:1fr 1fr; gap:32px }
.inspector section { min-width:0 }
h2 { margin:0 0 10px; font-size:15px; font-weight:600; letter-spacing:-.01em }
h2 svg { color:var(--muted) }
small { margin-left:auto; color:var(--muted); font-weight:450; letter-spacing:0; font-size:12px }
pre { white-space:pre-wrap; font:13px/1.65 var(--mono); color:var(--text); margin:0 }
pre+h2 { margin-top:18px; padding-top:16px; border-top:1px solid var(--line) }
article { padding:12px 15px }
article+article { margin-top:9px }
.check { flex-wrap:wrap; font-size:12px; font-weight:550 }
.check code { font-size:12px }
.check .pill { padding:2px 8px }
.bar { width:18%; margin-left:auto; height:5px; background:var(--line); border-radius:4px; overflow:hidden }
.bar::before { display:block; content:""; height:100%; width:var(--score); background:var(--tone) }
.score { width:38px; text-align:right }
p { font-size:14px; margin:7px 0 0; color:var(--text) }
.empty { text-align:center; padding:36px; color:var(--muted) }
@media(max-width:960px) {
  .stats { grid-template-columns:repeat(4,1fr); padding:16px 0 }
  .stats div:first-child { grid-column:1/-1; display:flex; align-items:center; gap:15px; margin-bottom:15px }
  .stats div:nth-child(2) { border:0 }
  .stats div:first-child dd { margin:0 }
  th,td { padding-inline:10px }
  th:first-child { padding-left:36px; width:29% }
  th:nth-child(3) { width:22% }
  .controls { flex-wrap:wrap }
  .search { min-width:min(240px,100%); max-width:none }
}
@media(max-width:760px) {
  header { flex-wrap:wrap; gap:12px }
  h1 { order:1; width:100%; padding:0; border:0 }
  .rate { margin-left:auto }
  .stats { margin:20px 0; grid-template-columns:repeat(2,1fr); row-gap:16px }
  .stats div:first-child { margin:0; flex-wrap:wrap }
  .stats div:nth-child(4) { border:0 }
  .controls { gap:10px }
  #filters { width:100% }
  #filters button { flex:auto; padding:8px 5px }
  #filters span { display:none }
  table,tbody:not([hidden]),td { display:block }
  thead { display:none }
  .overview { display:grid; grid-template-columns:minmax(0,1fr) minmax(0,1.25fr); gap:10px; align-items:center; padding:16px; border-top:1px solid var(--line) }
  .overview td { border:none; padding:0; max-width:100% }
  .overview td:first-child { grid-column:1/-1 }
  .overview td:nth-child(3) { justify-self:end }
  .overview .number { font-size:13px; padding-right:0 }
  .overview td:nth-child(4) { text-align:left }
  .status { justify-content:end }
  h2 { flex-wrap:wrap }
  .number::before { content:attr(data-label) " "; color:var(--muted) }
  .drawer,.inspector { display:block }
  .drawer td { padding:18px 16px }
  section+section { margin-top:20px }
}
@media(max-width:360px) {
  #theme { padding-inline:8px }
  #theme svg { display:none }
  .brand { font-size:24px; gap:4px }
}
</style>"#;

const JS: &str = r##"<script>
const root = document.documentElement;
const theme = document.getElementById("theme");
theme.onclick = () => {
  const dark = root.style.colorScheme
    ? root.style.colorScheme === "dark"
    : matchMedia("(prefers-color-scheme: dark)").matches;
  root.style.colorScheme = dark ? "light" : "dark";
};
const rows = document.querySelectorAll("tbody.result");
const search = document.getElementById("q");
const filters = document.querySelectorAll("#filters button");
function apply() {
  const term = search.value.trim().toLowerCase();
  const status = document.querySelector("#filters [aria-pressed=true]").value;
  let visible = 0;
  for (const row of rows) {
    row.hidden = !(status === "all" || row.classList.contains(status + "-row"))
      || (term !== "" && !row.textContent.toLowerCase().includes(term));
    if (!row.hidden) visible++;
  }
  document.getElementById("nomatch").hidden = visible > 0 || rows.length === 0;
}
search.oninput = apply;
for (const button of filters) {
  button.onclick = () => {
    for (const item of filters) item.setAttribute("aria-pressed", item === button);
    apply();
  };
}
for (const row of document.querySelectorAll(".overview")) {
  row.onclick = event => {
    if (!event.target.closest("summary") && !getSelection().toString()) row.querySelector("summary").click();
  };
}
</script>"##;

fn esc(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 8);
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(c),
        }
    }
    out
}

fn latency(ms: u64) -> String {
    if ms < 1000 {
        format!("{ms} ms")
    } else {
        format!("{:.2} s", ms as f64 / 1000.0)
    }
}

fn cost(usd: f64) -> String {
    if usd > 0.0 && usd < 0.0001 {
        return "&lt;$0.0001".into();
    }
    if usd > 0.0 && usd < 1.0 {
        let mut price = format!("${usd:.4}");
        while price.len() > 5 && price.ends_with('0') {
            price.pop();
        }
        return price;
    }
    format!("${usd:.2}")
}

fn icon(path: &str) -> String {
    format!(r#"<svg aria-hidden="true" viewBox="0 0 24 24"><path d="{path}"/></svg>"#)
}

fn push_summary(html: &mut String, report: &EvalReport) {
    let s = &report.stats;
    let title = report
        .description
        .as_deref()
        .filter(|d| !d.trim().is_empty())
        .unwrap_or("Evaluation report");
    html.push_str(&format!(
        r#"<header><div class="brand">{}pruf</div><h1>{}</h1>"#,
        icon("M3 12l6 6L21 5M3 5l5 5 4-4"),
        esc(title)
    ));
    if s.total > 0 {
        let rate = format!("{:.1}", s.pass_rate * 100.0);
        let rate = rate.trim_end_matches(".0");
        html.push_str(&format!(
            r#"<div class="rate"><span class="ring" style="--rate:{rate}%"></span>{rate}% passed</div>"#
        ));
    }
    html.push_str(&format!(
        r#"<button id="theme" aria-label="Toggle theme">{}Theme</button></header>
<dl class="stats"><div><dt>{}Test cases</dt><dd>{}"#,
        icon("M12 3a9 9 0 1 1 0 18 9 9 0 0 1 0-18M12 3v18a9 9 0 0 0 0-18Z"),
        icon("M12 3 2 8l10 5 10-5zM2 12l10 5 10-5M2 16l10 5 10-5"),
        s.total
    ));
    for (class, count, label) in [
        ("pass", s.passed, "passed"),
        ("fail", s.failed, "failed"),
        (
            "error",
            s.errors,
            if s.errors == 1 { "error" } else { "errors" },
        ),
    ] {
        if count > 0 {
            html.push_str(&format!(r#"<span class="{class}">{count} {label}</span>"#));
        }
    }
    html.push_str("</dd></div>");
    let responses = report.results.iter().filter_map(|r| r.response.as_ref());
    let priced = responses.clone().filter(|r| r.cost_usd.is_some()).count();
    let count = responses.count();
    let average = s
        .total_latency_ms
        .checked_div(count as u64)
        .map(latency)
        .unwrap_or_else(|| "—".into());
    let price = if priced > 0 {
        cost(s.total_cost_usd)
    } else {
        "—".into()
    };
    for (label, value, path) in [
        ("Avg latency", average, "M2 12h5l3-9 4 18 3-9h5"),
        (
            "Total latency",
            latency(s.total_latency_ms),
            "M12 3a9 9 0 1 0 0 18 9 9 0 1 0 0-18M12 7v5l3 2",
        ),
        (
            "Tokens",
            s.total_tokens.to_string(),
            "M12 2l9 5v10l-9 5-9-5V7zM3 7l9 5 9-5M12 12v10",
        ),
        (
            if priced > 0 && priced < count {
                "Known cost"
            } else {
                "Est. cost"
            },
            price,
            "M12 2v20M17 6H9.5a3.5 3.5 0 0 0 0 7h5a3 3 0 0 1 0 6H6",
        ),
    ] {
        html.push_str(&format!(
            "<div><dt>{}{label}</dt><dd>{value}</dd></div>",
            icon(path)
        ));
    }
    html.push_str("</dl>");
}

fn push_controls(html: &mut String, report: &EvalReport) {
    let s = &report.stats;
    html.push_str(&format!(
        r#"<div class="controls"><label class="search">{}<input id="q" type="search" placeholder="Search cases, prompts, outputs…" aria-label="Search results"></label>
<div id="filters" role="group" aria-label="Filter results">"#,
        icon("M10 3a7 7 0 1 0 0 14 7 7 0 0 0 0-14M15 15l6 6")
    ));
    for (value, label, count) in [
        ("all", "All", s.total),
        ("pass", "Passed", s.passed),
        ("fail", "Failed", s.failed),
        ("error", "Errors", s.errors),
        ("cached", "Cached", s.cached),
    ] {
        if count == 0 && value == "error" {
            continue;
        }
        let count = if count > 0 {
            format!("<span>{count}</span>")
        } else {
            String::new()
        };
        html.push_str(&format!(
            r#"<button value="{value}" aria-pressed="{}">{label}{count}</button>"#,
            value == "all"
        ));
    }
    html.push_str("</div></div>");
}

fn pill(status: &str) -> String {
    let (label, path) = match status {
        "pass" => ("Passed", "M4 12l5 5L20 6"),
        "fail" => ("Failed", "M6 6l12 12M6 18 18 6"),
        "error" => ("Error", "M12 4v10M12 19v1"),
        _ => ("Cached", "M13 2 4 14h7l-1 8 10-13h-8z"),
    };
    format!(
        r#"<span class="pill {status}">{}{label}</span>"#,
        icon(path)
    )
}

fn push_inspector(html: &mut String, row: &EvalRow) {
    html.push_str(&format!(
        r#"<div class="inspector"><section>
<h2>{}Rendered prompt<small>Case {} · Prompt {} · Test {}</small></h2><pre>{}</pre>"#,
        icon("M4 5l7 7-7 7M13 19h7"),
        row.index,
        row.prompt_index,
        row.test_index,
        esc(&row.prompt)
    ));
    if let Some(response) = &row.response {
        html.push_str(&format!(
            "<h2>{}Model output<small>{} tokens</small></h2><pre>{}</pre>",
            icon("M21 4H3v13h4v4l5-4h9zM8 9h8M8 13h5"),
            response.total_tokens,
            esc(&response.output)
        ));
    }
    if let Some(error) = &row.error {
        html.push_str(&format!(
            r#"<h2 class="error">Runtime error</h2><pre>{}</pre>"#,
            esc(error)
        ));
    }
    html.push_str(&format!(
        "</section><section><h2>{}Assertions",
        icon("M3 6l2 2 4-4M3 16l2 2 4-4M13 6h8M13 16h8")
    ));
    if row.assertions.is_empty() {
        html.push_str("</h2><p>No assertion results</p>");
    } else {
        let passed = row.assertions.iter().filter(|a| a.passed).count();
        html.push_str(&format!(
            "<small>{passed} of {} passed</small></h2>",
            row.assertions.len()
        ));
    }
    for (i, assertion) in row.assertions.iter().enumerate() {
        let status = if assertion.passed { "pass" } else { "fail" };
        let kind = if assertion.kind.is_empty() {
            format!("Check {}", i + 1)
        } else {
            esc(&assertion.kind)
        };
        let score = assertion.score * 100.0;
        let weight = if assertion.weight == 1.0 {
            String::new()
        } else {
            format!("<small>Weight {}</small>", assertion.weight)
        };
        html.push_str(&format!(
            r#"<article><div class="check"><code>{kind}</code>{}{weight}<span class="bar {status}" style="--score:{score}%"></span><span class="score">{score:.0}%</span></div><p>{}</p></article>"#,
            pill(status), esc(&assertion.reason)
        ));
    }
    html.push_str("</section></div>");
}

fn push_row(html: &mut String, row: &EvalRow) {
    let status = if row.error.is_some() {
        "error"
    } else if row.passed {
        "pass"
    } else {
        "fail"
    };
    let time = row
        .response
        .as_ref()
        .map(|r| latency(r.latency_ms))
        .unwrap_or_else(|| "—".into());
    let title = row
        .description
        .as_deref()
        .filter(|d| !d.trim().is_empty())
        .map(esc)
        .unwrap_or_else(|| format!("Prompt {} · Test {}", row.prompt_index, row.test_index));
    let hit = if row.cached { " cached-row" } else { "" };
    let cached = if row.cached {
        pill("cached")
    } else {
        String::new()
    };
    html.push_str(&format!(
        r#"<tbody class="result {status}-row{hit}"><tr class="overview">
<td><details><summary aria-controls="case-{}">{}{title}</summary></details></td>
<td><code>{}</code></td><td><div class="status">{}{cached}</div></td>
<td class="number" data-label="Score">{:.0}%</td><td class="number" data-label="Latency">{time}</td>
</tr><tr class="drawer" id="case-{}"><td colspan="5">"#,
        row.index,
        icon("M9 5l7 7-7 7"),
        esc(&row.provider),
        pill(status),
        row.score * 100.0,
        row.index
    ));
    push_inspector(html, row);
    html.push_str("</td></tr></tbody>\n");
}

/// Render a self-contained report. Untrusted strings are escaped as text,
/// never interpolated into the script, CSS, or HTML attributes.
pub fn render(report: &EvalReport) -> Result<String, PrufError> {
    let mut html = String::with_capacity(16 * 1024);
    html.push_str(r#"<!doctype html>
<html lang="en"><head><meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<meta http-equiv="Content-Security-Policy" content="default-src 'none'; style-src 'unsafe-inline'; script-src 'unsafe-inline'">
<title>pruf report</title>"#);
    html.push_str(CSS);
    html.push_str("</head><body><main>");
    push_summary(&mut html, report);
    push_controls(&mut html, report);
    html.push_str(r#"<div class="results"><table aria-label="Evaluation results">
<thead><tr><th>Test case</th><th>Provider</th><th>Status</th><th>Score</th><th>Latency</th></tr></thead>"#);
    if report.results.is_empty() {
        html.push_str(r#"<tbody><tr><td class="empty" colspan="5">No results</td></tr></tbody>"#);
    }
    for row in &report.results {
        push_row(&mut html, row);
    }
    html.push_str(r#"<tbody id="nomatch" hidden><tr><td class="empty" colspan="5">No matching results</td></tr></tbody>
</table></div></main>"#);
    html.push_str(JS);
    html.push_str("</body></html>\n");
    Ok(html)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compact_metrics_distinguish_free_unknown_and_small_costs() {
        assert_eq!(latency(42), "42 ms");
        assert_eq!(latency(1820), "1.82 s");
        assert_eq!(cost(0.0), "$0.00");
        assert_eq!(cost(0.000021), "&lt;$0.0001");
        assert_eq!(cost(0.0014), "$0.0014");
        assert_eq!(cost(0.12), "$0.12");
        assert_eq!(cost(2.517), "$2.52");
        let mut report = super::super::sample();
        report.stats.total_latency_ms = 3640;
        report.results[2].response = None;
        let html = render(&report).unwrap();
        assert!(html.contains("Avg latency</dt><dd>1.82 s"));
        assert!(html.contains("Est. cost</dt><dd>—"));
        assert!(
            !render(&EvalReport::default())
                .unwrap()
                .contains("0% passed")
        );
    }

    #[test]
    fn inspector_and_filters_keep_cache_and_outcome_independent() {
        let mut report = super::super::sample();
        report.results[1].cached = true;
        report.stats.cached = 1;
        report.results[1].assertions[0].kind = "not-contains".into();
        let html = render(&report).unwrap();
        for marker in [
            "prefers-color-scheme",
            "Toggle theme",
            "result fail-row cached-row",
            "Cached<span>1",
            "Errors<span>1",
            "Runtime error",
            "Rendered prompt",
            "Model output",
            "<code>not-contains</code>",
            "--score:50%",
        ] {
            assert!(html.contains(marker), "{marker}");
        }
        assert!(!html.contains("<select"));
    }

    #[test]
    fn older_json_without_assertion_type_uses_numbered_checks() {
        let mut report = super::super::sample();
        report.results[0].assertions[0].kind.clear();
        let json = super::super::json::render(&report).unwrap();
        let parsed = super::super::json::parse(&json).unwrap();
        assert!(render(&parsed).unwrap().contains("<code>Check 1</code>"));
    }

    #[test]
    fn self_contained_safe_inspectable_report() {
        let html = render(&super::super::sample()).unwrap();
        let lower = html.to_lowercase();
        for marker in [
            "<!doctype html",
            "<style",
            "<script",
            "<table",
            "<details",
            "<summary",
            "type=\"search\"",
            "pass",
            "fail",
            "case 1",
            "assertion",
            "prompt",
            "output",
        ] {
            assert!(lower.contains(marker), "{marker}");
        }
        for bad in [
            "<img",
            "<script src=",
            "<link rel=\"stylesheet\"",
            "</script><img",
            "innerhtml",
            "https://",
            "http://",
        ] {
            assert!(!lower.contains(bad), "{bad}");
        }
        assert!(html.contains("&lt;") || html.contains("\\u003c"));
        assert!(html.contains("<code>&lt;/script&gt;&lt;img src=x onerror=alert(1)&gt; &amp; &quot;hi&quot; &#39;</code>"));
        assert!(render(&EvalReport::default()).unwrap().contains("<table"));
    }
}
