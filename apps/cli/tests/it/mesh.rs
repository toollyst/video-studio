use std::fs;
use std::process::Command;

use kino_engine::{Is, Json, Model};

use super::fresh;

#[test]
fn the_file_of_a_shape_says_what_is_in_it() {
    let folder = fresh("mesh");
    let kino = |args: &[&str]| {
        let kino = Command::new(env!("CARGO_BIN_EXE_kino"))
            .current_dir(&folder)
            .arg("mesh")
            .args(args)
            .output();
        let out = kino.unwrap();
        let [said, why] = [out.stdout, out.stderr].map(|text| String::from_utf8(text).unwrap());
        (out.status.code().unwrap(), said, why)
    };
    let file = Model::block([1.0, 2.0, 0.7]).write().unwrap();
    let write = |name: &str, change: &dyn Fn(&mut Vec<u8>)| {
        let mut file = file.clone();
        change(&mut file);
        fs::write(folder.join(name), &file).unwrap();
    };
    write("box.kinomesh", &|_| {});
    write("newer.kinomesh", &|file| file[8] = 2);
    // The first corner is at a point that is not there. Before it are the sizes of six faces.
    write("broken.kinomesh", &|file| {
        let sizes = file
            .windows(24)
            .position(|six| six == [4, 0, 0, 0].repeat(6));
        file[sizes.unwrap() + 24] = 200;
    });
    write("cut.kinomesh", &|file| file.truncate(file.len() - 4));

    let (number, said, why) = kino(&["box.kinomesh"]);
    let is = "points: 8\nfaces: 6\ntriangles: 12\nparts: 0\ngroups: 0\nuvs: 1\ncolors: 0\n\
              bones: 0\nexpressions: 0\nsize: [1,2,0.7]\n";
    assert_eq!((number, &*said, &*why), (0, is, ""));
    let (number, said, _) = kino(&["box.kinomesh", "--json"]);
    let json = Json::read(&said, 1).unwrap();
    assert_eq!((number, said.lines().count()), (0, 1));
    assert_eq!(json.get("triangles").unwrap().is, Is::Number("12".into()));

    let (number, said, why) = kino(&["broken.kinomesh"]);
    assert_eq!((number, &*said), (1, ""));
    assert!(
        why.contains("why: corner 0: there is no such point"),
        "{why}"
    );
    let (number, _, why) = kino(&["cut.kinomesh"]);
    assert_eq!(number, 1);
    assert!(why.contains("the file is too short for it"), "{why}");
    for (args, says) in [
        (&["newer.kinomesh"][..], "a newer version wrote it"),
        (&["none.kinomesh"], "cannot be read"),
        (&[], "usage: kino mesh"),
        (&["--jso", "box.kinomesh"], "usage: kino mesh"),
        (&["--json"], "usage: kino mesh"),
    ] {
        let (number, said, why) = kino(args);
        assert_eq!((number, &*said), (2, ""), "{args:?}");
        assert!(why.contains(says), "{why}");
    }
    assert!(fs::read(folder.join("box.kinomesh")).unwrap() == file);
    assert_eq!(fs::read_dir(&folder).unwrap().count(), 4);
}
