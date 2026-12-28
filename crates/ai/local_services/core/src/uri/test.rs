use super::*;

const EVERY_KIND: [Command; 6] = [
    Command::ShowAll,
    Command::Show(ServiceId::LiveText),
    Command::Start(ServiceId::SearchIndex),
    Command::Stop(ServiceId::Agent),
    Command::Load(Module::Files),
    Command::Unload(Module::Mail),
];

#[test]
fn a_command_survives_its_link() {
    for command in EVERY_KIND {
        assert_eq!(Command::parse(&command.link()), Ok(command));
        // The navigation plugin treats a host and a first path part alike.
        let short = command.link().replacen(":///", "://", 1);
        assert_eq!(Command::parse(&short), Ok(command));
    }
}

#[test]
fn only_looking_needs_no_question() {
    let silent: Vec<Command> = EVERY_KIND
        .into_iter()
        .filter(|command| !command.needs_confirmation())
        .collect();
    assert_eq!(
        silent,
        [Command::ShowAll, Command::Show(ServiceId::LiveText)]
    );
}

#[test]
fn links_of_others_are_left_to_them() {
    let others = [
        "rox:///open?v=1&to=%2Fmd%2F1",
        "rox:///servicesx",
        "https://rox.local/services",
        "macro:///services",
        "rox://user@services/agent/stop",
        "rox://services:80/agent/stop",
        "services/agent",
        "",
    ];
    for link in others {
        assert_eq!(
            Command::parse(link),
            Err(UriError::NotAServicesLink),
            "{link}"
        );
    }
}

#[test]
fn unknown_parts_are_refused_and_never_guessed() {
    let unknown = |name: &str| Err(UriError::UnknownName(name.to_owned()));
    let action = |name: &str| Err(UriError::UnknownAction(name.to_owned()));
    assert_eq!(Command::parse("rox:///services/disk"), unknown("disk"));
    assert_eq!(
        Command::parse("rox:///services/Agent/stop"),
        unknown("Agent")
    );
    assert_eq!(
        Command::parse("rox:///services/modules/disk/load"),
        unknown("disk")
    );
    assert_eq!(
        Command::parse("rox:///services/agent/delete"),
        action("delete")
    );
    assert_eq!(
        Command::parse("rox:///services/agent/stop/now"),
        action("now")
    );
    assert_eq!(
        Command::parse("rox:///services/agent/stop?confirmed=1"),
        Err(UriError::Parameters)
    );
    assert_eq!(
        Command::parse("rox:///services#agent"),
        Err(UriError::Parameters)
    );
    let long = format!("rox:///services/{}", "a".repeat(MAX_LENGTH));
    assert_eq!(Command::parse(&long), Err(UriError::NotAServicesLink));
}
