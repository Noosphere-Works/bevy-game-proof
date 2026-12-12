//! An event's fields: its message, the code that wrote it, and the rest.

use {
    pure::observability::{
        format::{EventField, named_fields},
        source::AT_FIELD,
    },
    std::{fmt::Debug, mem::take},
    tracing::{
        Event,
        field::{Field, Visit},
    },
};

#[derive(Default)]
pub struct EventFieldVisitor {
    pub message: Option<String>,
    /// The code that wrote the line, kept out of [`Self::fields`] since the
    /// line shows it as its source.
    pub at: Option<String>,
    pub fields: Vec<EventField>,
    /// The named fields the log's writer carried in one field of its own,
    /// until [`event_fields`] puts them after the event's own.
    named: Vec<EventField>,
}

impl Visit for EventFieldVisitor {
    fn record_debug(&mut self, field: &Field, value: &dyn Debug) {
        self.record_value(field, format!("{value:?}"));
    }

    fn record_str(&mut self, field: &Field, value: &str) {
        self.record_value(field, value.to_owned());
    }

    fn record_bool(&mut self, field: &Field, value: bool) {
        self.record_value(field, value.to_string());
    }

    fn record_i64(&mut self, field: &Field, value: i64) {
        self.record_value(field, value.to_string());
    }

    fn record_u64(&mut self, field: &Field, value: u64) {
        self.record_value(field, value.to_string());
    }
}

impl EventFieldVisitor {
    fn record_value(&mut self, field: &Field, value: String) {
        if field.name() == "message" {
            self.message = Some(value);
        }
        else if field.name() == AT_FIELD {
            self.at = Some(value);
        }
        else if let Some(named) = named_fields(field.name(), &value) {
            self.named = named;
        }
        else {
            self.fields.push(EventField {
                name: field.name().to_owned(),
                value,
            });
        }
    }
}

pub fn event_fields(event: &Event<'_>) -> EventFieldVisitor {
    let mut visitor = EventFieldVisitor::default();

    event.record(&mut visitor);

    let mut named = take(&mut visitor.named);

    visitor.fields.append(&mut named);

    visitor
}

#[cfg(test)]
mod tests {
    use {
        crate::observability::field::EventFieldVisitor,
        pure::observability::format::EventField,
        tracing::{
            field::{Empty, Visit},
            info_span,
            subscriber::with_default,
        },
        tracing_subscriber::registry::Registry,
    };

    #[test]
    fn a_value_of_each_kind_is_kept_as_its_text_under_its_name() {
        let mut visitor = EventFieldVisitor::default();

        // A span's fields stand in for an event's: the visitor reads names.
        with_default(Registry::default(), || {
            let span = info_span!("probe", ready = Empty, offset = Empty, count = Empty);
            let fields = span.metadata().unwrap().fields();
            let field = |name| fields.field(name).unwrap();

            visitor.record_bool(&field("ready"), true);
            visitor.record_i64(&field("offset"), -1);
            visitor.record_u64(&field("count"), 3);
        });

        let kept = visitor
            .fields
            .iter()
            .map(|EventField { name, value }| (name.as_str(), value.as_str()))
            .collect::<Vec<_>>();

        assert_eq!(kept, [("ready", "true"), ("offset", "-1"), ("count", "3")]);
    }
}
