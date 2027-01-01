//! A text as every system takes it.

/// The first characters of `text`, `most` of them, without those that control a terminal or that no system takes, but where `keeps`
/// says so: a line's end that it does not keep is a space. What is cut ends with an ellipsis.
#[must_use]
pub fn plain(text: &str, most: usize, keeps: fn(char) -> bool) -> String {
    let refused = |each: &char| each.is_control() || matches!(each, '\u{fffe}' | '\u{ffff}');
    let text = text.replace("\r\n", "\n");
    // One that parts two words still does.
    let spaced = text.chars().map(|each| {
        if each.is_control() && each.is_whitespace() && !keeps(each) {
            ' '
        } else {
            each
        }
    });
    let mut shown = spaced.filter(|each| keeps(*each) || !refused(each));
    let mut cut: String = shown.by_ref().take(most).collect();
    if shown.next().is_some() {
        cut.pop();
        cut.push('…');
    }
    cut
}
