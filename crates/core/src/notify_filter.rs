//! Rules that hide notifications, matched with regular expressions.
use crate::config::NotifyFilter;
use regex::{Regex, RegexBuilder};

/// One notification filter, with each filled field compiled.
struct Rule {
    app: Option<Regex>,
    title: Option<Regex>,
    body: Option<Regex>,
}

fn compile(pattern: &str) -> Result<Option<Regex>, String> {
    let pattern = pattern.trim();
    if pattern.is_empty() {
        return Ok(None);
    }
    RegexBuilder::new(pattern).case_insensitive(true).build().map(Some).map_err(|e| format!("{pattern}: {}", e.to_string().lines().last().unwrap_or("invalid regular expression")))
}

impl Rule {
    fn build(filter: &NotifyFilter) -> Result<Option<Self>, String> {
        let app = compile(&filter.app)?;
        let title = compile(&filter.title)?;
        let body = compile(&filter.body)?;
        if app.is_none() && title.is_none() && body.is_none() {
            return Ok(None);
        }
        Ok(Some(Self { app, title, body }))
    }
    /// Every filled field has to match. The app field also checks the app id.
    fn hits(&self, app: &str, aumid: &str, title: &str, body: &str) -> bool {
        self.app.as_ref().is_none_or(|r| r.is_match(app) || !aumid.is_empty() && r.is_match(aumid))
            && self.title.as_ref().is_none_or(|r| r.is_match(title))
            && self.body.as_ref().is_none_or(|r| r.is_match(body))
    }
}

/// All filters of a screen. Rules that do not compile are left out.
pub struct Filters(Vec<Rule>);

impl Filters {
    pub fn new(filters: &[NotifyFilter]) -> Self {
        Self(filters.iter().filter_map(|f| Rule::build(f).ok().flatten()).collect())
    }
    pub fn hits(&self, app: &str, aumid: &str, title: &str, body: &str) -> bool {
        self.0.iter().any(|r| r.hits(app, aumid, title, body))
    }
}

/// Check a new rule before it is kept. An empty rule is valid too and matches nothing.
pub fn check(filter: &NotifyFilter) -> Result<(), String> {
    Rule::build(filter).map(|_| ())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn filter(app: &str, title: &str, body: &str) -> NotifyFilter {
        NotifyFilter { app: app.into(), title: title.into(), body: body.into() }
    }

    #[test]
    fn fields_are_regular_expressions_and_every_filled_one_must_match() {
        let rules = Filters::new(&[filter("discord", "weekly", "sale|promo")]);
        assert!(rules.hits("Discord", "Discord.exe", "Weekly digest", "Big SALE today"));
        assert!(!rules.hits("Discord", "Discord.exe", "Weekly digest", "hello"));
        assert!(!rules.hits("Slack", "Slack.exe", "Weekly digest", "sale"));
        assert!(!rules.hits("Discord", "Discord.exe", "Daily digest", "sale"));
    }

    #[test]
    fn empty_fields_match_anything_and_the_app_field_checks_the_id_too() {
        let by_app = Filters::new(&[filter("", "", "spam")]);
        assert!(by_app.hits("Any", "", "Any", "spam"));
        let by_id = Filters::new(&[filter("Microsoft\\.WindowsStore", "", "")]);
        assert!(by_id.hits("Microsoft Store", "Microsoft.WindowsStore_8wekyb3d8bbwe!App", "x", "y"));
        let any = Filters::new(&[filter("", "", "x")]);
        assert!(!any.hits("a", "b", "c", ""));
    }

    #[test]
    fn bad_and_empty_rules_are_not_used() {
        assert!(check(&filter("(", "", "")).is_err());
        assert!(check(&filter("", "", "")).is_ok());
        let rules = Filters::new(&[filter("[", "", ""), filter("", "weekly", ""), filter("", "", "ok")]);
        assert!(rules.hits("a", "b", "c", "ok"));
        assert!(!rules.hits("x", "y", "daily", "nope"));
        assert!(!Filters::new(&[filter("[", "", "")]).hits("a", "b", "c", "d"));
        let rules = Filters::new(&[filter("", "", "ok"), filter("", "", "other")]);
        assert!(rules.hits("a", "b", "c", "ok other"));
    }
}
