use anki::template::RenderedNode;
use once_cell::sync::Lazy;
use regex::Regex;

static TAG_REGEX: Lazy<Regex> = Lazy::new(|| Regex::new("<[^>]+>").expect("valid regex"));

pub fn rendered_nodes_to_html(nodes: &[RenderedNode]) -> String {
    nodes
        .iter()
        .map(|node| match node {
            RenderedNode::Text { text } => text.as_str(),
            RenderedNode::Replacement { current_text, .. } => current_text.as_str(),
        })
        .collect()
}

pub fn rendered_nodes_to_plain_text(nodes: &[RenderedNode]) -> String {
    let html = rendered_nodes_to_html(nodes);
    let sanitized = ammonia::clean(&html);
    let without_tags = TAG_REGEX.replace_all(&sanitized, "");
    htmlescape::decode_html(&without_tags).unwrap_or(without_tags.into_owned())
}
