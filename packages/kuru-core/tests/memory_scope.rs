use kuru_core::{
    ActorPhase, DurableLocation, MemoryLayout, MemoryScope, MemoryScopeKind, Mode, ModeProfile,
    validate_identity_namespace, visibility::Request,
};

#[test]
fn canonical_scope_rejects_ambiguous_names_before_path_or_namespace_use() {
    let digest = "08ac".repeat(16);
    for bad in [
        "".to_owned(),
        "personal".into(),
        "other/abc".into(),
        format!("identity/{digest}"),
        format!("Personal/{digest}"),
        format!("project/{}", digest.to_uppercase()),
        format!("personal/{}", &digest[1..]),
        format!("personal/0{digest}"),
        format!("personal/😊{digest}"),
        format!("personal/../{digest}"),
        format!("personal/{digest}/"),
        format!("personal/{digest}\0"),
    ] {
        assert!(MemoryScope::parse(&bad).is_err(), "{bad:?}");
    }
    assert!(
        validate_identity_namespace(
            "personal/bad",
            Mode::Ifs,
            "one",
            "personal/bad/ifs/identity/one"
        )
        .is_err()
    );
}

#[test]
fn personal_notes_and_stores_bind_the_exact_scope_layout_owner_and_mode() -> anyhow::Result<()> {
    let digest = "f0".repeat(32);
    let person = format!("personal/{digest}");
    let project = format!("project/{digest}");
    let personal = MemoryScope::parse(&person)?;
    let local = MemoryScope::parse(&project)?;
    assert_ne!(personal, local);
    assert_eq!(local.kind(), MemoryScopeKind::Project);
    assert_eq!(personal.kind(), MemoryScopeKind::Personal);
    assert_eq!(local.digest(), personal.digest());
    assert_eq!(personal.as_str(), person);
    for mode in Mode::ALL {
        let profile = ModeProfile::builtin(mode);
        let actor = &profile.roles.seeds()[0].id;
        let request = Request {
            scope: &project,
            actor,
            session: "session",
            view: "main",
            phase: ActorPhase::Speak,
            completed_turns: 0,
        };
        let grant = profile.grant(request)?;
        assert!(
            profile
                .grant(Request {
                    scope: &person,
                    ..request
                })
                .is_err()
        );
        let default_note = DurableLocation::Notes {
            layout: &MemoryLayout::Reference {},
            owner: actor,
        };
        assert_eq!(
            grant.notes_namespace(),
            local.namespace(mode, default_note)?
        );
        for layout in [
            MemoryLayout::Reference {},
            MemoryLayout::Suffix { name: "one".into() },
            MemoryLayout::Grouped {
                history: "history".into(),
                notes: "notes".into(),
            },
        ] {
            let address = DurableLocation::Notes {
                layout: &layout,
                owner: actor,
            };
            let name = personal.namespace(mode, address)?;
            assert_eq!(name, format!("{person}/{mode}/notes/{actor}"));
            assert!(
                validate_identity_namespace(
                    &person,
                    mode,
                    actor,
                    &format!("{person}/{mode}/identity/{actor}"),
                )
                .is_err()
            );
            assert_eq!(
                local.namespace(mode, address)?,
                layout.resolve(&project, mode, actor)?.notes
            );
            assert!(layout.resolve(&person, mode, actor).is_err());
            personal.check_namespace(mode, address, &name)?;
            assert!(local.check_namespace(mode, address, &name).is_err());
            assert!(
                personal
                    .check_namespace(
                        mode,
                        DurableLocation::Notes {
                            layout: &layout,
                            owner: "other"
                        },
                        &name
                    )
                    .is_err()
            );
            assert!(
                personal
                    .check_namespace(mode, address, &format!("{name}/other"))
                    .is_err()
            );
            for owner in ["", "..", "../other", "x\0"] {
                assert!(
                    personal
                        .namespace(
                            mode,
                            DurableLocation::Notes {
                                layout: &layout,
                                owner
                            }
                        )
                        .is_err()
                );
            }
        }
    }
    let shared = DurableLocation::Store("daily");
    let name = personal.namespace(Mode::Freudian, shared)?;
    assert_eq!(name, format!("{person}/freudian/stores/daily"));
    personal.check_namespace(Mode::Freudian, shared, &name)?;
    assert!(personal.check_namespace(Mode::Ifs, shared, &name).is_err());
    assert!(
        local
            .check_namespace(Mode::Freudian, shared, &name)
            .is_err()
    );
    assert!(
        personal
            .namespace(Mode::Ifs, DurableLocation::Store("../daily"))
            .is_err()
    );
    Ok(())
}
