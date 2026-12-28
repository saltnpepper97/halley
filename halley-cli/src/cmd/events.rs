use super::Action;
use crate::api::EventTopic;

pub(super) const TOPICS: &[(&str, EventTopic)] = &[
    ("workspaces", EventTopic::Workspaces),
    ("windows", EventTopic::Windows),
    ("outputs", EventTopic::Outputs),
    ("config", EventTopic::Config),
    ("geometry", EventTopic::WindowGeometry),
    ("screen", EventTopic::Screen),
    ("overview", EventTopic::Overview),
];

pub(super) fn parse(args: &[String]) -> Result<Action, String> {
    if args.iter().any(|arg| arg == "-h" || arg == "--help") {
        return Ok(Action::EventsHelp);
    }
    let mut topics = Vec::new();
    for arg in args {
        let topic = TOPICS
            .iter()
            .find(|(name, _)| name == arg)
            .map(|(_, topic)| *topic)
            .ok_or_else(|| format!("unknown event topic {arg:?}"))?;
        if !topics.contains(&topic) {
            topics.push(topic);
        }
    }
    if topics.is_empty() {
        // The first two change with every frame of a move, and a Halley from before the
        // last would refuse them all, so they are only sent when asked for.
        topics.extend(TOPICS.iter().map(|(_, topic)| *topic));
        topics.retain(|topic| {
            !matches!(
                topic,
                EventTopic::WindowGeometry | EventTopic::Screen | EventTopic::Overview
            )
        });
    }
    Ok(Action::Events(topics))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(args: &[&str]) -> Result<Action, String> {
        super::parse(&args.iter().map(|arg| arg.to_string()).collect::<Vec<_>>())
    }

    #[test]
    fn topics_are_chosen_by_name_and_every_frame_only_when_asked_for() {
        assert_eq!(
            parse(&["workspaces", "workspaces"]),
            Ok(Action::Events(vec![EventTopic::Workspaces]))
        );
        let Ok(Action::Events(all)) = parse(&[]) else {
            panic!("no topics");
        };
        assert_eq!(all.len(), 4);
        assert!(!all.contains(&EventTopic::WindowGeometry));
        assert!(!all.contains(&EventTopic::Screen));
        assert!(parse(&["clusters"]).is_err());
        assert_eq!(parse(&["--help"]), Ok(Action::EventsHelp));
    }
}
