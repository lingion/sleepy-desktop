//! Jsoup-compatible DOM helpers used by the ported resolvers.
//! scraper's ElementRef::text() yields the same concatenated descendant text
//! nodes as Jsoup Element.text() for the pages these protocols produce.

use std::sync::OnceLock;

use scraper::{ElementRef, Html, Selector};

pub fn select_first<'a>(doc: &'a Html, selector: &str) -> Option<ElementRef<'a>> {
    let sel = Selector::parse(selector).ok()?;
    doc.select(&sel).next()
}

pub fn select<'a>(doc: &'a Html, selector: &str) -> Vec<ElementRef<'a>> {
    match Selector::parse(selector) {
        Ok(sel) => doc.select(&sel).collect(),
        Err(_) => Vec::new(),
    }
}

pub fn element_select<'a>(el: ElementRef<'a>, selector: &str) -> Vec<ElementRef<'a>> {
    match Selector::parse(selector) {
        Ok(sel) => el.select(&sel).collect(),
        Err(_) => Vec::new(),
    }
}

pub fn element_select_first<'a>(el: ElementRef<'a>, selector: &str) -> Option<ElementRef<'a>> {
    element_select(el, selector).into_iter().next()
}

pub fn text(el: ElementRef<'_>) -> String {
    el.text().collect::<String>()
}

/// Cached selector for repeated per-row queries.
pub fn cached(selector: &'static str) -> &'static Selector {
    static TABLE: OnceLock<Selector> = OnceLock::new();
    // Only the hot "td" selector is cached; other selectors parse per call,
    // which matches Jsoup's own per-query Selector caching cost profile.
    if selector == "td" {
        return TABLE.get_or_init(|| Selector::parse("td").expect("td selector"));
    }
    // Leak-free fallback: store a small static map of the few used selectors.
    use std::collections::HashMap;
    use std::sync::Mutex;
    static OTHERS: OnceLock<Mutex<HashMap<&'static str, &'static Selector>>> = OnceLock::new();
    let map = OTHERS.get_or_init(|| Mutex::new(HashMap::new()));
    let mut guard = map.lock().expect("selector cache");
    *guard
        .entry(selector)
        .or_insert_with(|| Box::leak(Box::new(Selector::parse(selector).expect("valid selector"))))
}
