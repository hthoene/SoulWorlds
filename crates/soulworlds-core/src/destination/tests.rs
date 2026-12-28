use super::*;
use crate::anchor::{Anchor, Anchors};
use crate::name::new_world;
use crate::world::{Entry, Environment, Identity};

struct Kim(View);

fn key(text: &str) -> Key {
    Key::parse(text).unwrap()
}

fn place(world: &str, at: [f64; 3]) -> Place {
    Place {
        world: key(world),
        at,
        pitch: 5.0,
        yaw: 50.0,
    }
}

impl Around for Kim {
    fn view(&self) -> &View {
        &self.0
    }
    fn here(&self) -> Option<Place> {
        Some(place("lobby", [1.5, 64.0, -1.5]))
    }
    fn player(&self, name: &str) -> Option<Place> {
        (name == "Lee").then(|| place("arena", [9.0, 70.0, 9.0]))
    }
    fn respawn(&self, name: Option<&str>) -> Option<Respawn> {
        name.is_none().then(|| Respawn {
            place: place("lobby", [0.0, 60.0, 0.0]),
            is_forced: false,
        })
    }
    fn last(&self, world: &Key) -> Option<Place> {
        (world.short() == "arena").then(|| place("arena", [7.0, 70.0, 7.0]))
    }
}

fn view() -> View {
    let entries = ["Arena", "lobby", "sky:islands"].map(|name| {
        let (name, key) = new_world(name).unwrap();
        let mut entry = Entry::new(name, key, Environment::Normal);
        entry.identity = Some(Identity(1));
        entry
    });
    let mut view = View::new(Arc::default(), entries.into());
    let hub = Anchor::new("Hub", place("arena", [1.0, 2.0, 3.0]), &view);
    view.anchors = Anchors::new([hub]);
    view
}

/// Kind, name in permissions, and where it is; or the key of what is wrong.
fn go(view: &View, text: &str) -> Result<(&'static str, String, Target), String> {
    let loaded = |text: &str| (text == "extra").then(|| key("extra"));
    let reader = Reader {
        view,
        loaded: &loaded,
    };
    let wrong = |what: Message| format!("{what:?}");
    let read = reader.read(text).map_err(wrong)?;
    let target = read.resolve(&Kim(view.clone())).map_err(wrong)?;
    Ok((read.kind(), read.name(view), target))
}

#[test]
fn every_form_leads_where_it_says() {
    let view = view();
    let spawn = |world, yaw| Target::spawn(key(world), yaw);
    let at_bed = |place| Target {
        needs_bed: true,
        ..Target::at(place)
    };
    for (text, kind, name, target) in [
        ("arena", "w", "Arena", spawn("arena", None)),
        ("W:ARENA", "w", "Arena", spawn("arena", None)),
        ("w:arena:se", "w", "Arena", spawn("arena", Some(-45.0))),
        ("arena:North", "w", "Arena", spawn("arena", Some(180.0))),
        (
            "sky:islands",
            "w",
            "sky_islands",
            spawn("sky:islands", None),
        ),
        (
            "w:sky:islands:w",
            "w",
            "sky_islands",
            spawn("sky:islands", Some(90.0)),
        ),
        ("extra", "w", "extra", spawn("extra", None)),
        (
            "a:hub",
            "a",
            "Hub",
            Target::at(place("arena", [1.0, 2.0, 3.0])),
        ),
        (
            "pl:Lee",
            "pl",
            "Lee",
            Target::at(place("arena", [9.0, 70.0, 9.0])),
        ),
        (
            "r:@self",
            "r",
            "@self",
            at_bed(place("lobby", [0.0, 60.0, 0.0])),
        ),
        (
            "b:playerbed",
            "r",
            "@self",
            at_bed(place("lobby", [0.0, 60.0, 0.0])),
        ),
    ] {
        assert_eq!(
            go(&view, text),
            Ok((kind, name.to_owned(), target)),
            "{text}"
        );
    }
}

#[test]
fn exact_places_count_from_the_one_who_goes() {
    let view = view();
    let at = |text: &str| {
        let (_, _, target) = go(&view, text).unwrap();
        assert!(target.is_exact, "{text}");
        (target.world.short().to_owned(), target.spot, target.thrown)
    };
    let spot = |at, pitch, yaw| Spot::At { at, pitch, yaw };
    assert_eq!(
        at("e:arena:10,64.5,-3"),
        ("arena".into(), spot([10.0, 64.5, -3.0], 5.0, 50.0), None)
    );
    assert_eq!(
        at("e:arena:~,~5,~-1:10:90"),
        ("arena".into(), spot([1.5, 69.0, -2.5], 10.0, 90.0), None)
    );
    assert_eq!(
        at("e:sky:islands:1,2,3:0:0"),
        ("sky:islands".into(), spot([1.0, 2.0, 3.0], 0.0, 0.0), None)
    );
    assert_eq!(
        at("e:@here"),
        ("lobby".into(), spot([1.5, 64.0, -1.5], 5.0, 50.0), None)
    );
    let (_, _, thrown) = at("ca:arena:1,2,3:-90:0:4");
    let [x, y, z] = thrown.unwrap();
    assert!(x.abs() < 1e-6 && (y - 4.0).abs() < 1e-6 && z.abs() < 1e-6);
    let (_, _, thrown) = at("ca:arena:1,2,3:0:-90:500");
    assert!((thrown.unwrap()[0] - 10.0).abs() < 1e-6);
}

#[test]
fn what_leads_nowhere_says_why() {
    let view = view();
    for (text, why) in [
        ("moon", "no-world"),
        ("w:moon:n", "no-world"),
        ("arena:up", "not-a-direction"),
        ("a:hub:n", "no-anchor"),
        ("pl:Anna", "no-player"),
        ("pl:", "no-player"),
        ("r:Lee", "no-respawn-of"),
        ("e:arena", "not-exact"),
        ("e:arena:1,2", "not-coordinates"),
        ("e:arena:1,2,NaN", "not-coordinates"),
        ("e:arena:1,2,99999999", "not-coordinates"),
        ("e:arena:1,2,3:4", "not-angles"),
        ("ca:arena:1,2,3:4:5", "not-a-cannon"),
        ("ca:arena:1,2,3:4:5:fast", "not-a-number"),
        ("", "no-world"),
        (":", "no-world"),
        ("ä:ü", "no-world"),
    ] {
        let wrong = go(&view, text).unwrap_err();
        assert!(
            wrong.contains(&format!("travel.{why}\"")),
            "{text}: {wrong}"
        );
    }
}

#[test]
fn an_anchor_does_not_lead_into_another_world_with_the_name() {
    let mut view = view();
    view.edit(&key("arena"), |world| world.identity = Some(Identity(2)));
    assert!(go(&view, "a:hub").unwrap_err().contains("anchor.lost"));
    view.take(&key("arena"));
    assert!(go(&view, "a:hub").unwrap_err().contains("anchor.lost"));
}

#[test]
fn places_to_keep_are_read_with_and_without_a_world() {
    let view = view();
    let reader = Reader {
        view: &view,
        loaded: &|_| None,
    };
    let here = place("lobby", [1.5, 64.0, -1.5]);
    let read = |text| Wanted::read(text, &reader).and_then(|wanted| wanted.place(Some(&here)));
    let at = |world, at, pitch, yaw| {
        Ok(Place {
            world: key(world),
            at,
            pitch,
            yaw,
        })
    };
    assert_eq!(read("1,2,3"), at("lobby", [1.0, 2.0, 3.0], 0.0, 0.0));
    assert_eq!(
        read("sky:islands:~,2,~1,10,20"),
        at("sky:islands", [1.5, 2.0, -0.5], 10.0, 20.0)
    );
    for wrong in ["", "1,2", "1,2,3,4", "moon:1,2,3", "1,2,x"] {
        assert!(read(wrong).is_err(), "{wrong}");
    }
    let without = |text| Wanted::read(text, &reader).unwrap().place(None);
    assert!(without("arena:1,2,3").is_ok() && without("1,2,3").is_err());
    assert!(without("arena:~,2,3").is_err());
}
