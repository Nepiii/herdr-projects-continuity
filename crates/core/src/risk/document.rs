//! What the class of risk reads in a document: the section `### Liste avant/après des montants`, the section
//! `### Ce que reçoit un tiers`, and the same table in the register. Whatever is not in that form is said, not guessed.
use crate::json::*;

pub const AMOUNTS: &str = "Liste avant/après des montants";
pub const THIRD_PARTIES: &str = "Ce que reçoit un tiers";
const NO_AMOUNT: &str = "aucun montant ne change";
const NO_THIRD_PARTY: &str = "aucun envoi, brouillon, fichier ni écran pour un tiers";
/// One row: an amount's names (the declared columns), before and after; a third party's flow, field and value.
pub type Line = Vec<String>;

/// The lines of the section under `### <title>`, up to the next heading of its level or above.
pub fn section(text: &str, title: &str) -> Result<Vec<String>, String> {
    let heading = format!("### {title}");
    let lines: Vec<&str> = text.lines().collect();
    let at: Vec<usize> = (0..lines.len()).filter(|n| lines[*n].trim_end() == heading).collect();
    let [at] = at[..] else { return Err(if at.is_empty() { format!("le plan n'a pas de section « {title} »") } else { format!("le plan a plusieurs sections « {title} »") }) };
    let ends = |l: &&&str| { let n = l.chars().take_while(|c| *c == '#').count(); !((1..=3).contains(&n) && l[n..].starts_with(' ')) };
    Ok(lines[at + 1..].iter().take_while(ends).map(|l| l.trim().to_string()).filter(|l| !l.is_empty()).collect())
}
fn says(lines: &[String], phrase: &str) -> bool { matches!(lines, [one] if one.trim_end_matches('.').to_lowercase() == phrase) }
/// A table row's cells; a `\|` is a bar in the text.
fn cells(line: &str) -> Option<Vec<String>> {
    let inner = line.strip_prefix('|')?.strip_suffix('|')?;
    let text = inner.replace("\\|", "\u{1}");
    Some(text.split('|').map(|c| c.replace('\u{1}', "|").split_whitespace().collect::<Vec<_>>().join(" ")).collect())
}
fn is_rule(row: &[String]) -> bool { row.iter().all(|c| c.contains('-') && c.chars().all(|x| x == '-' || x == ':')) }
/// The rows of a table, only the columns asked for, in that order; a cell that is there for every `full` one.
fn table(lines: &[String], title: &str, columns: &[&[&str]], full: &[usize]) -> Result<Vec<Line>, String> {
    let bad = |why: &str| format!("section « {title} » illisible : {why}");
    let rows: Vec<Vec<String>> = lines.iter().map(|l| cells(l).ok_or_else(|| bad(&format!("« {l} »")))).collect::<Result<_, _>>()?;
    let [head, rule, body @ ..] = &rows[..] else { return Err(bad("ni phrase ni table")) };
    if rule.len() != head.len() || !is_rule(rule) || body.is_empty() { return Err(bad("ni phrase ni table")); }
    let mut at = vec![];
    for names in columns {
        let found: Vec<usize> = (0..head.len()).filter(|n| names.contains(&head[*n].to_lowercase().as_str())).collect();
        let [n] = found[..] else { return Err(bad(&format!("colonne {}", names[0]))) };
        at.push(n);
    }
    body.iter().map(|row| {
        if row.len() != head.len() { return Err(bad(&format!("« {} »", row.join(" | ")))); }
        let line: Line = at.iter().map(|n| row[*n].clone()).collect();
        if full.iter().any(|n| line[*n].is_empty()) { return Err(bad(&format!("« {} »", row.join(" | ")))); }
        Ok(line)
    }).collect()
}
/// `1 234,50 €` is `1234.50`; nothing there is the claim that appears or disappears. What is no amount stays as written.
fn amount(text: &str) -> String {
    let t = text.trim();
    if ["", "-", "–", "—"].contains(&t) { return "—".into(); }
    let bare: String = t.trim_end_matches('€').chars().filter(|c| !c.is_whitespace()).collect::<String>().replace(',', ".");
    if bare.is_empty() || !bare.chars().all(|c| c.is_ascii_digit() || c == '.' || c == '-') { return t.to_string(); }
    bare.parse::<f64>().map(|n| format!("{n:.2}")).unwrap_or_else(|_| t.to_string())
}
/// The plan's list, its rows named by the columns `keys`: empty when it says that no amount changes.
pub fn amounts(lines: &[String], keys: &[String]) -> Result<Vec<Line>, String> {
    if says(lines, NO_AMOUNT) { return Ok(vec![]); }
    let lower: Vec<String> = keys.iter().map(|k| k.to_lowercase()).collect();
    let mut columns: Vec<Vec<&str>> = lower.iter().map(|k| vec![k.as_str()]).collect();
    columns.extend([vec!["montant avant", "avant"], vec!["montant après", "après"]]);
    let columns: Vec<&[&str]> = columns.iter().map(|c| c.as_slice()).collect();
    let rows = table(lines, AMOUNTS, &columns, &(0..keys.len()).collect::<Vec<_>>())?;
    let n = keys.len();
    Ok(rows.into_iter().map(|l| { let mut row = l[..n].to_vec(); row.extend([amount(&l[n]), amount(&l[n + 1])]); row }).collect())
}
/// The same rows as verify's replay gives them: the fields `keys`, `avant` and `apres`.
pub fn amounts_of(list: &[Value], keys: &[String]) -> Result<Vec<Line>, String> {
    list.iter().map(|r| {
        let of = |k: &str| match r.get(k) { Some(Value::String(s)) => Some(amount(s)), Some(Value::Number(n)) => Some(amount(&n.to_string())), Some(Value::Null) => Some("—".into()), _ => None };
        let names: Vec<String> = keys.iter().map(|k| r.s(k).to_string()).collect();
        match (of("avant"), of("apres")) {
            (Some(a), Some(b)) if names.iter().all(|x| !x.is_empty()) => Ok(names.into_iter().chain([a, b]).collect()),
            _ => Err(format!("sortie de verify : ligne illisible {r}")),
        }
    }).collect()
}
const COLUMNS: [&[&str]; 3] = [&["flux"], &["champ"], &["valeur"]];
/// The plan's table: empty when it says that nobody outside receives anything.
pub fn third_parties(lines: &[String]) -> Result<Vec<Line>, String> {
    if says(lines, NO_THIRD_PARTY) { return Ok(vec![]); }
    table(lines, THIRD_PARTIES, &COLUMNS, &[0, 1, 2])
}
/// The register's rows: those of each table with a flow column, wherever it stands in it.
pub fn registry(text: &str) -> Result<Vec<Line>, String> {
    let lines: Vec<String> = text.lines().map(|l| l.trim().to_string()).collect();
    let mut out = vec![];
    for block in lines.split(|l| !l.starts_with('|')).filter(|b| b.len() > 1) {
        if cells(&block[0]).is_some_and(|h| h.iter().any(|c| c.to_lowercase() == "flux")) { out.extend(table(block, "registre des tiers", &COLUMNS, &[0, 1, 2])?); }
    }
    Ok(out)
}
