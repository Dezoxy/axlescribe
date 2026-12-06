use std::{collections::BTreeMap, fmt};

use serde::Serialize;

use super::{BlockMap, Field};

#[derive(Debug, Serialize)]
pub struct BlockMapComparison<'a> {
    schema_version: u8,
    source: &'static str,
    pub complete: bool,
    before: MapMetadata<'a>,
    after: MapMetadata<'a>,
    warnings: Vec<&'static str>,
    groups: Vec<GroupComparison<'a>>,
}

#[derive(Debug, Serialize)]
struct MapMetadata<'a> {
    controller: &'a str,
    date: &'a [String; 5],
    complete: bool,
    warnings: &'a [String],
}

impl<'a> From<&'a BlockMap> for MapMetadata<'a> {
    fn from(map: &'a BlockMap) -> Self {
        Self {
            controller: &map.controller,
            date: &map.date,
            complete: map.complete,
            warnings: &map.warnings,
        }
    }
}

#[derive(Debug, Serialize)]
struct GroupComparison<'a> {
    group: &'a str,
    state: GroupState,
    before: Vec<Occurrence<'a>>,
    after: Vec<Occurrence<'a>>,
    field_changes: Vec<FieldChange<'a>>,
}

#[derive(Debug, Serialize)]
struct Occurrence<'a> {
    fields: &'a [Field],
}

#[derive(Debug, Serialize)]
struct FieldChange<'a> {
    position: usize,
    before: Option<&'a Field>,
    after: Option<&'a Field>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "snake_case")]
enum GroupState {
    Unchanged,
    Changed,
    ObservedBeforeOnly,
    ObservedAfterOnly,
    Ambiguous,
}

impl GroupState {
    fn label(&self) -> &'static str {
        match self {
            Self::Unchanged => "unchanged",
            Self::Changed => "changed",
            Self::ObservedBeforeOnly => "observed before only",
            Self::ObservedAfterOnly => "observed after only",
            Self::Ambiguous => "ambiguous",
        }
    }
}

#[derive(Default)]
struct Occurrences<'a> {
    before: Vec<Occurrence<'a>>,
    after: Vec<Occurrence<'a>>,
}

/// Compare saved observations using the printed group identifiers as keys.
pub fn compare<'a>(before: &'a BlockMap, after: &'a BlockMap) -> BlockMapComparison<'a> {
    let mut occurrences = BTreeMap::<&str, Occurrences<'a>>::new();
    for group in &before.groups {
        occurrences
            .entry(&group.group)
            .or_default()
            .before
            .push(Occurrence {
                fields: &group.fields,
            });
    }
    for group in &after.groups {
        occurrences
            .entry(&group.group)
            .or_default()
            .after
            .push(Occurrence {
                fields: &group.fields,
            });
    }
    let groups = before
        .groups
        .iter()
        .chain(&after.groups)
        .filter_map(|row| {
            let group = row.group.as_str();
            let sides = occurrences.remove(group)?;
            let mut field_changes = Vec::new();
            let state = match (sides.before.as_slice(), sides.after.as_slice()) {
                ([before], [after]) => {
                    for index in 0..before.fields.len().max(after.fields.len()) {
                        let before = before.fields.get(index);
                        let after = after.fields.get(index);
                        if before != after {
                            field_changes.push(FieldChange {
                                position: index + 1,
                                before,
                                after,
                            });
                        }
                    }
                    if field_changes.is_empty() {
                        GroupState::Unchanged
                    } else {
                        GroupState::Changed
                    }
                }
                ([_], []) => GroupState::ObservedBeforeOnly,
                ([], [_]) => GroupState::ObservedAfterOnly,
                _ => GroupState::Ambiguous,
            };
            Some(GroupComparison {
                group,
                state,
                before: sides.before,
                after: sides.after,
                field_changes,
            })
        })
        .collect();

    let complete = before.complete && after.complete;
    let mut warnings = Vec::new();
    if before.controller != after.controller {
        warnings.push(
            "Printed controller labels differ. Verify that the maps refer to the same controller.",
        );
    }
    if !complete {
        warnings.push("At least one input is incomplete. A group observed on one side may be missing from the other capture.");
    }
    BlockMapComparison {
        schema_version: 1,
        source: "vcds_classic_measuring_block_csv_comparison",
        complete,
        before: before.into(),
        after: after.into(),
        warnings,
        groups,
    }
}

fn write_field(f: &mut fmt::Formatter<'_>, field: Option<&Field>) -> fmt::Result {
    match field {
        Some(field) => write!(f, "{:?} [{:?}]", field.value, field.data_type),
        None => write!(f, "(no field)"),
    }
}

impl fmt::Display for BlockMapComparison<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(f, "Source: VCDS classic measuring-block CSV comparison")?;
        let status = if self.complete {
            "complete"
        } else {
            "incomplete"
        };
        writeln!(f, "Report: {status}")?;
        for (side, map) in [("Before", &self.before), ("After", &self.after)] {
            writeln!(
                f,
                "{side} controller: {:?} ({})",
                map.controller,
                if map.complete {
                    "complete"
                } else {
                    "incomplete"
                }
            )?;
            writeln!(f, "{side} date: {:?}", map.date)?;
            for warning in map.warnings {
                writeln!(f, "{side} warning: {warning}")?;
            }
        }
        for warning in &self.warnings {
            writeln!(f, "Warning: {warning}")?;
        }
        for group in &self.groups {
            writeln!(f, "\nGroup {}: {}", group.group, group.state.label())?;
            for (side, occurrences) in [("Before", &group.before), ("After", &group.after)] {
                for (index, occurrence) in occurrences.iter().enumerate() {
                    writeln!(f, "  {side} occurrence {}", index + 1)?;
                    for (position, field) in occurrence.fields.iter().enumerate() {
                        write!(f, "    Field {}: ", position + 1)?;
                        write_field(f, Some(field))?;
                        writeln!(f)?;
                    }
                }
            }
            for change in &group.field_changes {
                write!(f, "  Field {} changed: ", change.position)?;
                write_field(f, change.before)?;
                write!(f, " -> ")?;
                write_field(f, change.after)?;
                writeln!(f)?;
            }
        }
        Ok(())
    }
}
