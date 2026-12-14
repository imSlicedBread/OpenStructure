//! Length entry only. Unitless values and all model/worker values remain metres.
pub(crate) const HELP: &str =
    "Metres by default. Feet and inches also work, e.g. 3.5 ft, 32 in or 2'-8 1/2\".";

fn integer(s: &str) -> Option<f64> {
    if !s.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    s.parse::<u32>().ok().map(f64::from)
}

// An unsigned decimal, a proper fraction or a whole number plus a fraction.
fn magnitude(s: &str) -> Option<f64> {
    let s = s.trim();
    let Some((left, right)) = s.split_once('/') else {
        return s
            .bytes()
            .all(|b| b.is_ascii_digit() || b == b'.')
            .then(|| s.parse::<f64>().ok())
            .flatten();
    };
    let (whole, numerator) = match left.rsplit_once([' ', '-']) {
        Some((w, n)) => (integer(w.trim_end())?, integer(n)?),
        None => (0., integer(left)?),
    };
    let denominator = integer(right)?;
    (numerator > 0. && numerator < denominator).then(|| whole + numerator / denominator)
}

fn inches(text: &str) -> Option<f64> {
    let body = text.strip_prefix(['+', '-']).unwrap_or(text);
    let sign = if text.starts_with('-') { -1. } else { 1. };
    let value = if let Some((feet, rest)) = body.split_once('\'') {
        if rest.is_empty() {
            magnitude(feet)? * 12.
        } else {
            let tail = rest.strip_prefix('-').unwrap_or(rest).trim_start();
            let extra = magnitude(tail.strip_suffix('"')?)?;
            if extra >= 12. {
                return None;
            }
            integer(feet.trim())? * 12. + extra
        }
    } else {
        magnitude(body.strip_suffix('"')?)?
    };
    Some(sign * value)
}

pub(crate) fn metres(input: &str) -> Result<f64, ()> {
    let input = input.trim();
    let signed;
    let text = if let Some(rest) = input.strip_prefix('−') {
        signed = format!("-{rest}");
        &signed
    } else {
        input
    };
    if let Ok(value) = text.parse::<f64>() {
        return value.is_finite().then_some(value).ok_or(());
    }
    let normalized = text
        .to_ascii_lowercase()
        .replace("ft", "'")
        .replace("in", "\"")
        .replace(['′', '’'], "'")
        .replace(['″', '”'], "\"");
    let value = inches(&normalized).ok_or(())? * 254. / 10000.;
    value.is_finite().then_some(value).ok_or(())
}

/// Defer keyboard edits until Enter or focus loss. A partial "3" on the
/// way to "3 ft" must never resize the draft to three metres.
pub(crate) fn drag(value: &mut f64) -> eframe::egui::DragValue<'_> {
    eframe::egui::DragValue::new(value)
        .custom_parser(|text| metres(text).ok())
        .update_while_editing(false)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn imperial_drag_keyboard_waits_for_commit_and_respects_escape() {
        use eframe::egui::{self, Event, Key};
        for (suffix, key, expected) in [
            (" ft", Key::Enter, 0.9144),
            (" ft", Key::Escape, 1.0),
            (" ft 1/0 in", Key::Enter, 1.0),
        ] {
            let ctx = egui::Context::default();
            let mut value = 1.;
            let mut frame = |events| {
                let mut pos = egui::Pos2::ZERO;
                let _ = ctx.run(
                    egui::RawInput {
                        events,
                        ..Default::default()
                    },
                    |ctx| {
                        egui::CentralPanel::default().show(ctx, |ui| {
                            let response = ui.add(drag(&mut value).speed(0.01).suffix(" m"));
                            pos = response.rect.center();
                        });
                    },
                );
                (value, pos)
            };
            let pos = frame(vec![]).1;
            frame(vec![Event::PointerMoved(pos)]);
            for pressed in [true, false] {
                frame(vec![Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed,
                    modifiers: Default::default(),
                }]);
            }
            frame(vec![]);
            assert_eq!(frame(vec![Event::Text("3".into())]).0, 1.);
            assert_eq!(frame(vec![Event::Text(suffix.into())]).0, 1.);
            frame(vec![Event::Key {
                key,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: Default::default(),
            }]);
            assert_eq!(frame(vec![]).0, expected, "{suffix} {key:?}");
        }
    }

    #[test]
    fn signed_architectural_lengths() {
        for (text, expected) in [
            ("−1.25", -1.25),
            ("1e-3", 0.001),
            (" +3.0 ", 3.),
            ("3.5 FT", 1.0668),
            ("-.5in", -0.0127),
            ("+6'", 1.8288),
            ("1/2\"", 0.0127),
            ("24-1/2 in", 0.6223),
            ("2'-8 1/2\"", 0.8255),
            ("-2 ft 8.5 in", -0.8255),
            ("−2′ 8 1/2″", -0.8255),
            ("0'11\"", 0.2794),
            ("1 1/2 ft", 0.4572),
            ("12\"", 0.3048),
        ] {
            assert_eq!(metres(text), Ok(expected), "{text}");
        }
    }
    #[test]
    fn reject_ambiguous_or_invalid_lengths() {
        for text in [
            "",
            "NaN",
            "-inf",
            "1e999",
            "1/2",
            "1/0\"",
            "1/1\"",
            "2/1\"",
            "'",
            "-\"",
            "1'-",
            "3' 4",
            "3.5' 2\"",
            "2' 12\"",
            "-1' - -3\"",
            "4' +1\"",
            "1in ft",
            "4\" 2'",
            "2 ft -3 in",
            "1ftft",
            "1''",
            "1\"\"",
            "1,,2",
            "1.2 1/2\"",
            "--4in",
            "1e2ft",
            "1m",
            "1ft + 3in",
        ] {
            assert!(metres(text).is_err(), "{text}");
        }
    }
}
