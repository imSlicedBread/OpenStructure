//! Instance marks and project-wide door/window sequences.
use crate::{Model, OpeningDefinition, OpeningKind};
use os_core::{Error, Id, Result, ensure};

pub fn validate_opening_mark(mark: &str) -> Result<()> {
    ensure(
        !mark.is_empty()
            && mark == mark.trim()
            && mark.len() <= 64
            && !mark.chars().any(char::is_control),
        "opening mark must be trimmed and contain 1 to 64 bytes without control characters",
    )
}

impl Model {
    pub fn opening_mark(&self, id: Id) -> Option<&str> {
        self.opening_marks.get(&id).map(String::as_str)
    }

    /// Continue the sequence for this kind across types, levels and views.
    pub fn next_opening_mark(&self, kind: OpeningKind) -> Result<String> {
        let prefix = match kind {
            OpeningKind::Door => "D-",
            OpeningKind::Window => "W-",
        };
        let mut maximum = 0;
        for (id, mark) in &self.opening_marks {
            let Some((start, digits)) = mark.split_at_checked(prefix.len()) else {
                continue;
            };
            if !start.eq_ignore_ascii_case(prefix)
                || digits.is_empty()
                || !digits.bytes().all(|byte| byte.is_ascii_digit())
            {
                continue;
            }
            let opening = self
                .openings
                .get(id)
                .ok_or_else(|| Error::Invalid("opening mark has no opening".into()))?;
            let opening_kind = match opening.parameters.definition {
                OpeningDefinition::Legacy { kind, .. } => kind,
                OpeningDefinition::Typed { type_id } => {
                    self.opening_types
                        .get(&type_id)
                        .ok_or_else(|| Error::Invalid("opening type missing".into()))?
                        .parameters
                        .kind
                }
            };
            if opening_kind == kind {
                let number: u64 = digits
                    .parse()
                    .map_err(|_| Error::Invalid("opening mark sequence is exhausted".into()))?;
                maximum = maximum.max(number);
            }
        }
        let next = maximum
            .checked_add(1)
            .ok_or_else(|| Error::Invalid("opening mark sequence is exhausted".into()))?;
        Ok(format!("{prefix}{next:03}"))
    }
}

pub(crate) fn validate(model: &Model) -> Result<()> {
    for (id, mark) in &model.opening_marks {
        ensure(
            model.openings.contains_key(id),
            "opening mark has no opening",
        )?;
        validate_opening_mark(mark)?;
    }
    Ok(())
}
