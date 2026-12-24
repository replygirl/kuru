use kuru_core::arrangement::{Effect, Exchange, Observation, Party, Reason};

pub(super) fn summary(event: Observation) -> String {
    match event {
        Observation::Tier { tier, reason } => {
            let cause = match reason {
                Reason::First => "first opportunity",
                Reason::Failed => "draft failed",
                Reason::Unavailable => "no earlier peer",
                Reason::Recovering => "earlier peers rest",
                Reason::Return => "returned",
            };
            format!("Tier {} · {cause}", tier.saturating_add(1))
        }
        Observation::Blocked { link } => format!("Link {} · out of reach", link.saturating_add(1)),
        Observation::Strength { link, strength } => {
            format!("Link {} · strength {strength:.2}", link.saturating_add(1))
        }
        Observation::Coupled {
            link,
            effect,
            affected,
        } => {
            let action = match effect {
                Effect::Suppress => "suppressed",
                Effect::Release => "released",
                Effect::Charge => "charged",
                Effect::Raise => "raised",
                Effect::Reach { .. } => "withheld",
            };
            format!("Link {} · {affected} {action}", link.saturating_add(1))
        }
        Observation::Contact {
            party, exchange, ..
        } => {
            let party = match party {
                Party::Person => "Person",
                Party::Group => "Group",
                Party::Surroundings => "Surroundings",
            };
            let event = match exchange {
                Exchange::Input => "input",
                Exchange::Reply => "reply",
                Exchange::FollowUp => "follow-up",
            };
            format!("{party} · {event}")
        }
    }
}
