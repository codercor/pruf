use super::{EvalReport, EvalRow};
use crate::PrufError;

const CSS: &str = r#"<style>
:root{--ink:#1a2332;--muted:#5c6b7f;--line:#dfe5ec;--teal:#0e7c86;--teal-ink:#0b5a61;--bg:#f6f8fa;--card:#ffffff;--ok:#1c7a3d;--ok-bg:#e7f5ec;--bad:#b3372f;--bad-bg:#fbeceb;--err:#8a5a00;--err-bg:#fdf3e0}
*{box-sizing:border-box}
body{margin:0;padding:24px;background:var(--bg);color:var(--ink);font:14px/1.45 -apple-system,BlinkMacSystemFont,"Segoe UI",Roboto,Helvetica,Arial,sans-serif}
main{max-width:1080px;margin:0 auto}
h1{font-size:19px;margin:0 0 4px}
h1+p{margin:0 0 16px;color:var(--muted)}
.kpis{display:flex;flex-wrap:wrap;gap:8px;margin:0 0 16px}
.kpi{background:var(--card);border:1px solid var(--line);border-radius:8px;padding:8px 14px;min-width:92px}
.kpi b{display:block;font-size:18px;line-height:1.2;color:var(--teal-ink)}
.kpi span{font-size:11px;text-transform:uppercase;letter-spacing:.05em;color:var(--muted)}
.kpi.k-ok b{color:var(--ok)}.kpi.k-bad b{color:var(--bad)}.kpi.k-err b{color:var(--err)}
.controls{display:flex;gap:8px;margin:0 0 12px;flex-wrap:wrap}
.controls input,.controls select{border:1px solid var(--line);border-radius:6px;padding:6px 10px;font:inherit;background:var(--card);color:var(--ink)}
.controls input{flex:1 1 240px;min-width:180px}
.tablewrap{overflow-x:auto;background:var(--card);border:1px solid var(--line);border-radius:8px}
table{border-collapse:collapse;width:100%;font-size:13px}
th,td{padding:7px 10px;text-align:left;border-bottom:1px solid var(--line);vertical-align:top;white-space:nowrap}
th{font-size:11px;text-transform:uppercase;letter-spacing:.05em;color:var(--muted);background:var(--card);position:sticky;top:0}
th.det,td.det{white-space:normal;min-width:280px}
tr:last-child td{border-bottom:none}
.chip{display:inline-block;border-radius:10px;padding:1px 9px;font-size:11px;font-weight:600}
.st-pass{color:var(--ok);background:var(--ok-bg)}
.st-fail{color:var(--bad);background:var(--bad-bg)}
.st-error{color:var(--err);background:var(--err-bg)}
td.desc{white-space:normal;min-width:160px;overflow-wrap:anywhere}
td pre{white-space:pre-wrap;word-break:break-word;margin:4px 0;font:12px/1.4 ui-monospace,SFMono-Regular,Menlo,Consolas,monospace;background:var(--bg);border:1px solid var(--line);border-radius:6px;padding:8px}
details{margin:2px 0;max-width:100%}
summary{cursor:pointer;color:var(--teal);font-weight:600}
dl{margin:8px 0 2px;display:grid;grid-template-columns:110px minmax(0,1fr);gap:2px 8px}
dt{font-size:11px;text-transform:uppercase;letter-spacing:.05em;color:var(--muted);padding-top:4px}
dd{margin:0;min-width:0}
ul{margin:0;padding-left:18px}
li{overflow-wrap:anywhere}
.empty td{color:var(--muted);text-align:center;padding:22px}
</style>"#;

const JS: &str = r#"<script>
(function () {
  var rows = document.querySelectorAll("tr.r");
  var search = document.getElementById("q");
  var filter = document.getElementById("f");
  var nomatch = document.getElementById("nomatch");
  function apply() {
    var term = search.value.trim().toLowerCase();
    var status = filter.value;
    var visible = 0;
    for (var i = 0; i < rows.length; i++) {
      var row = rows[i];
      var okStatus = status === "all" || row.classList.contains(status);
      var okTerm = !term || row.textContent.toLowerCase().indexOf(term) !== -1;
      row.hidden = !(okStatus && okTerm);
      if (!row.hidden) visible++;
    }
    nomatch.hidden = visible > 0 || rows.length === 0;
  }
  search.addEventListener("input", apply);
  filter.addEventListener("change", apply);
})();
</script>"#;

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

fn kpi(html: &mut String, value: &str, label: &str, class: &str) {
    html.push_str(&format!(
        "<div class=\"kpi {class}\"><b>{value}</b><span>{label}</span></div>"
    ));
}

fn push_kpis(html: &mut String, report: &EvalReport) {
    let s = &report.stats;
    html.push_str("<section class=\"kpis\">");
    kpi(html, &s.total.to_string(), "total", "");
    kpi(html, &s.passed.to_string(), "passed", "k-ok");
    kpi(html, &s.failed.to_string(), "failed", "k-bad");
    kpi(html, &s.errors.to_string(), "errors", "k-err");
    kpi(html, &s.cached.to_string(), "cached", "");
    kpi(
        html,
        &format!("{:.0}%", s.pass_rate * 100.0),
        "pass rate",
        "",
    );
    kpi(html, &s.total_tokens.to_string(), "tokens", "");
    let known_cost = report
        .results
        .iter()
        .any(|r| r.response.as_ref().and_then(|resp| resp.cost_usd).is_some());
    let cost = if known_cost {
        let v = s.total_cost_usd;
        if v.abs() < 1.0 {
            format!("${v:.6}")
        } else {
            format!("${v:.4}")
        }
    } else {
        "\u{2014}".to_string()
    };
    kpi(html, &cost, "known cost", "");
    kpi(html, &format!("{} ms", s.total_latency_ms), "latency", "");
    html.push_str("</section>");
}

fn push_row(html: &mut String, row: &EvalRow) {
    let status = if row.error.is_some() {
        "error"
    } else if row.passed {
        "pass"
    } else {
        "fail"
    };
    let latency = row
        .response
        .as_ref()
        .map(|r| format!("{} ms", r.latency_ms))
        .unwrap_or_default();
    let cached = if row.cached { "cached" } else { "" };
    let description = row.description.as_deref().unwrap_or_default();
    html.push_str(&format!(
        "<tr class=\"r {status}\"><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td class=\"desc\">{}</td>\
<td><span class=\"chip st-{status}\">{status}</span></td><td>{:.0}%</td><td>{cached}</td><td>{latency}</td><td class=\"det\">",
        row.index,
        esc(&row.provider),
        row.prompt_index,
        row.test_index,
        esc(description),
        row.score * 100.0,
    ));
    html.push_str("<details><summary>inspect</summary><dl>");
    html.push_str("<dt>Prompt</dt><dd><pre>");
    html.push_str(&esc(&row.prompt));
    html.push_str("</pre></dd>");
    html.push_str("<dt>Output</dt><dd><pre>");
    if let Some(resp) = &row.response {
        html.push_str(&esc(&resp.output));
    }
    html.push_str("</pre></dd>");
    html.push_str("<dt>Assertions</dt><dd><ul>");
    for a in &row.assertions {
        let a_status = if a.passed { "pass" } else { "fail" };
        html.push_str(&format!(
            "<li><span class=\"chip st-{}\">{}</span> score {:.0}% weight {:.1} &mdash; {}</li>",
            a_status,
            a_status,
            a.score * 100.0,
            a.weight,
            esc(&a.reason)
        ));
    }
    html.push_str("</ul></dd>");
    if let Some(err) = &row.error {
        html.push_str("<dt>Runtime error</dt><dd><pre>");
        html.push_str(&esc(err));
        html.push_str("</pre></dd>");
    }
    html.push_str("</dl></details></td></tr>");
}

/// Render a fully self-contained, offline single-file HTML report.
/// All dynamic content is HTML-escaped; the embedded script never
/// interpolates untrusted values and never uses `innerHTML`.
pub fn render(report: &EvalReport) -> Result<String, PrufError> {
    let mut html = String::with_capacity(16 * 1024);
    html.push_str("<!doctype html>\n<html lang=\"en\">\n<head>\n<meta charset=\"utf-8\">\n");
    html.push_str("<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n");
    html.push_str("<title>pruf report</title>\n");
    html.push_str(CSS);
    html.push_str("</head>\n<body>\n<main>\n");
    html.push_str("<h1>pruf evaluation report</h1>\n");
    let description = report.description.as_deref().unwrap_or_default();
    html.push_str(&format!("<p>{}</p>\n", esc(description)));
    push_kpis(&mut html, report);
    html.push_str(
        "<div class=\"controls\">\n\
<input id=\"q\" type=\"search\" placeholder=\"Search provider, prompt, output, assertion\" aria-label=\"Search results\">\n\
<select id=\"f\" aria-label=\"Filter by status\">\n\
<option value=\"all\" selected>all statuses</option>\n\
<option value=\"pass\">passed</option>\n\
<option value=\"fail\">failed</option>\n\
<option value=\"error\">errors</option>\n\
</select>\n</div>\n",
    );
    html.push_str("<div class=\"tablewrap\"><table>\n<thead><tr>\n");
    for head in [
        "case",
        "provider",
        "prompt",
        "test",
        "description",
        "status",
        "score",
        "cache",
        "latency",
        "details",
    ] {
        html.push_str(&format!("<th>{head}</th>"));
    }
    html.push_str("</tr></thead>\n<tbody>\n");
    if report.results.is_empty() {
        html.push_str("<tr class=\"empty\"><td colspan=\"10\">no results</td></tr>\n");
    } else {
        for row in &report.results {
            push_row(&mut html, row);
        }
        html.push_str(
            "<tr id=\"nomatch\" class=\"empty\" hidden><td colspan=\"10\">no matching results</td></tr>\n",
        );
    }
    html.push_str("</tbody>\n</table></div>\n</main>\n");
    html.push_str(JS);
    html.push_str("</body>\n</html>\n");
    Ok(html)
}

#[cfg(test)]
mod tests {
    use super::*;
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
        assert!(render(&EvalReport::default()).unwrap().contains("<table"));
    }
}
