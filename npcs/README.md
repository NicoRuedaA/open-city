# bevy-face

People for games, from short codes: players of a team, or the people of a Spanish town from 6 to 85 years, as portraits or from head to toe. A Bevy 0.20 plugin, an editor, and commands that make pictures and animated 3D models in bulk. Ported from the JavaScript `face-generator` project.

![Portraits of 28 generated players](docs/faces.jpg)

Up close, with skin detail from a scanned head and pores of different people:

![Close-ups of six generated players](docs/closeups.jpg)

## The program

```sh
cargo run -p face-app                       # editor, gallery and teams
cargo run -p face-app -- batch --count 1000 --size 256 --output portraits
cargo run -p face-app -- batch --codes codes.txt
cargo run -p face-app -- batch --team 25 --colors 1d4ed8,facc15 --body yes
cargo run -p face-app -- batch --presentation feminine --age 18-35 --skin 5-8 --hair box-braids-01
cargo run -p face-app -- batch --lighting stadium --turn 0 --lens 1.5
cargo run -p face-app -- batch --expression smile --gaze left
cargo run -p face-app -- batch --expression smile,eyes_closed_l=1   # single muscles
cargo run -p face-app -- batch --body no                      # a plain shirt, faster
cargo run -p face-app -- batch --body yes --size 1024      # head to toe
cargo run -p face-app -- batch --body yes --clothes street --pose walking
cargo run -p face-app -- batch --count 1 --body yes --pose running --film 3   # 90 pictures
cargo run -p face-app -- batch --town yes --body yes          # people of a town
cargo run -p face-app -- batch --town yes --age 6-12
cargo run -p face-app -- batch --town yes --trade waiter --body yes
```

`cargo run -p face-app -- --help` lists all the options. The editor changes every trait, and the gallery offers new faces to start from:

![Editor with a face and its traits](docs/editor.jpg)

![Gallery of random faces](docs/gallery.jpg)

## People of a town

`Profile::someone(seed)` is anybody in a street in Spain, and `Profile::citizen(seed, age, presentation)` someone of an age from 6 to 85:

![28 people of a town](docs/town.jpg)

![The same people from head to toe](docs/town-bodies.jpg)

The same two people at 6, 10, 14, 20, 35, 50, 65 and 80 years:

![A woman and a man at eight ages](docs/ages.jpg)

- **Who they are.** Ages, sexes and countries of birth have the shares of the population of Spain on 1 January 2026 [9]. How skin tones, eyes and hair go with a place of birth is an assumption.
- **Children** have the stature and the body mass index of the WHO reference [10, 11], with the overweight measured in Spain [12], and heads and faces with the proportions that Snyder et al. measured from 2 to 19 years [13]. Nobody under 18 has a trade or tattoos, and nobody under 16 a beard, sideburns or a bald crown, whatever a code asks for. `Profile::is_minor` tells the game who is under 18.
- **Adults** have the stature of those born in the same decade [14] and the body mass index of the Spanish health survey of 2023 [15], not that of athletes.
- **Age** shows after 60 in deeper folds and lines, thinner lips and spots. Hair turns grey at a different age and speed for everybody [16], players as well, and men lose it as counted by Severi et al. [17].
- **Clothes** are those for the street, by age. One in eight of the adults up to 66 wears the uniform of one of ten trades (`Extra::Trade`, `Profile::working_as`): police, nurse, paramedic, builder, waiter, courier, street cleaner, mechanic, cook and guard. They are inventions, with no text or badge of any real organization; how usual each one is has no source.

![The ten trades](docs/trades.jpg)

Portraits show the uniform down to the chest; the rest needs the whole body. `docs/plan-npcs.md`, in Spanish, lists all the figures with their sources and the assumptions.

9. INE, *Estadística Continua de Población*, 1 January 2026, [table 56937](https://www.ine.es/jaxiT3/Tabla.htm?t=56937).
10. WHO, [Height-for-age (5-19 years)](https://www.who.int/tools/growth-reference-data-for-5to19-years/indicators/height-for-age).
11. WHO, [BMI-for-age (5-19 years)](https://www.who.int/tools/growth-reference-data-for-5to19-years/indicators/bmi-for-age).
12. AESAN, *Estudio ALADINO 2023*.
13. R. G. Snyder et al., *Anthropometry of Infants, Children, and Youths to Age 18 for Product Safety Design*, UM-HSRI-77-17 (1977).
14. NCD Risk Factor Collaboration, "A century of trends in adult human height", *eLife* 5:e13410 (2016).
15. INE, *Encuesta de Salud de España 2023*.
16. S. Panhard et al., *Br J Dermatol* 167:865-73 (2012).
17. G. Severi et al., *Br J Dermatol* 149:1207-13 (2003).

## Whole bodies

The same heads also come on a whole body, always dressed. Seven random players, up close and head to toe:

![Seven random players: face and whole body](docs/players.jpg)

The colors of the kit are those of the face code, and so are its design, number and crest:

![Twelve players in their kit](docs/bodies.jpg)

`--clothes street` dresses them in one of six tops (T-shirt, sweatshirt, hoodie, shirt, polo or track jacket) in 20 colors, plain, striped or checked; one of seven bottoms (jeans, slim jeans, chinos, joggers, shorts, skirt or dress), and one of four pairs of shoes. The seed chooses, and the code can too:

![The same players in street clothes](docs/bodies-street.jpg)

There are ten poses (`Pose::ALL`): standing, ready, waving, celebrating, talking, walking, running, sprinting, jumping and guarding, for goalkeepers. New players walk and run each in their own way: one of three moments of the step, with their own stride, arms and lean. Whoever just stands does so in one of five ways, chosen by the seed: arms hanging, one or both hands on the hips, hands behind the back or clasped in front. The other nine poses:

![Nine poses](docs/poses.jpg)

Every pose is also a movement: `Look::moment` says at which millisecond of it somebody is, and `--film` takes 30 pictures a second, with blinking and with lips that move in `talking`. Hips and legs walk and run as measured on people [18, 19], whoever is shorter takes quicker steps, and jumps last as long as gravity says. Long hair goes on where the head has just been: it rises when they come down, and trails behind whoever runs. Outdoors the grass is sharp where they stand, and goes back under their feet in films. `--takes 8` keeps the shutter open: each picture adds up eight moments, so fast arms and legs blur as in a real camera, for eight times the work.

"Whole body" in the editor shows the body, with its clothes, pose and measures:

![Editor with a whole body](docs/editor-body.jpg)

- **Measures** (`Measure::ALL`): height in centimeters (100 to 210, and from 140 for those of 16 or more), and weight, muscle, shoulders, waist and legs from 0 to 100 with the average at 50.
- **Usual body.** Every code already has one, by seed, presentation and age. The mean stature is that of 19-year-olds in Spain: 176.1 cm for men and 162.0 cm for women [1]. Its spread, and the girths of chest, waist and buttocks, come from ANSUR II [2]. New players weigh about as much for their height as professional football players do [6]: a mean body mass index of 23.3 for men and 21.6 for women, measured on 120 of them. Those with older codes keep their usual body.
- **Proportions.** The head follows the stature as in ANSUR II, so players are on average 7.6 heads tall. `Figure::scale` gives the meters per unit of the mesh, because the head keeps its size there and the body changes; `PortraitRenderer::load_figure` takes it with the body.
- **Chosen body.** Changing a measure gives an `SF5` code: the code of the face plus the six measures. The face stays the same, and "Usual body" goes back to the shorter code.
- **Cloth** falls on every body anew, by position based dynamics [3, 4, 5], and always the same way for the same player.

Limits: ANSUR II measured US Army personnel, so it does not represent other populations or players of 16. Skirts and dresses reach the knee and have opaque shorts under them. Except when standing, the fingers have one shape per pose.

1. NCD Risk Factor Collaboration, "Height and body-mass index trajectories of school-aged children and adolescents from 1985 to 2019", *The Lancet* 396 (2020), 1511-1524.
2. C. C. Gordon et al., *2012 Anthropometric Survey of U.S. Army Personnel: Methods and Summary Statistics*, NATICK/TR-15/007 (2014).
3. M. Müller et al., "Position Based Dynamics", *J. Vis. Commun. Image R.* 18 (2007).
4. M. Macklin et al., "Small Steps in Physics Simulation", SCA 2019.
5. T.-Y. Kim et al., "Long Range Attachments", SCA 2012.
6. C. Petri et al., *Sports* 12(3):69 (2024), [table 1](https://pmc.ncbi.nlm.nih.gov/articles/PMC10975034): 184 men and 173 women.
18. C. A. Fukuchi, R. K. Fukuchi and M. Duarte, "A public dataset of overground and treadmill walking kinematics and kinetics in healthy individuals", [data](https://doi.org/10.6084/m9.figshare.5722711).
19. R. K. Fukuchi, C. A. Fukuchi and M. Duarte, "A public dataset of running biomechanics and the effects of running speed on lower extremity kinematics and kinetics", [data](https://doi.org/10.6084/m9.figshare.4543435).

## Garments made elsewhere

Models from another program can be worn too: jackets, dresses, shoes, handbags, backpacks. Each one is a folder in `garments/` with a sheet (`garment.toml`) and a light model that `tools/import_garment.py` makes from an FBX. They are laid on the average body and taken from there to any build and pose, and adults wear them with `BodyGenerator::wearing` or `--wear`:

```sh
cargo run -p face-app -- batch --town yes --body yes --clothes street --age 25-60 --wear tailored-blazer,leather-handbag
```

`garments-local/` works the same and stays out of git, for those with real brands. `docs/prendas.md`, in Spanish, tells how to add one without programming.

## Kits and teams

A shirt has one of twelve designs (`Extra::Design`), short sleeves, long sleeves or an undershirt, a number from 1 to 99 and a crest. Here from the front and from behind:

![The twelve designs, front and back](docs/kits.jpg)

- **Crests** combine 8 outlines, 6 partitions and 16 symbols. They, the figures and the tattoos are drawn by `tools/build_marks.py`; none is a real badge or a copy of one, but nobody has searched the registers of trademarks.
- **Numbers** are as high as UEFA asks for [7]: about 30 cm on the back for men and 27 cm for women, 13 cm on the chest and 10 cm on the shorts, measured in pictures of players from 140 to 210 cm tall. Between a number and what is behind it there are at least 30 units of lightness (L*), computed from the colors of the code; on mixed patterns the number stands on a patch.
- **Goalkeepers** wear other colors than their team, with gloves, and one in five has long trousers. **Captains** wear an armband with a C.
- With the kit, nobody wears earrings, sunglasses, or hats other than a goalkeeper's cap, as Law 4 asks [8].

`Team::new` makes a whole squad, and so do `batch --team` and the page "Team" of the program: the same kit and crest, every number once, one captain, three goalkeepers in 25, at most two players with the same haircut, and no two with the same haircut, hair color and beard.

![Sixteen players of one team](docs/team.jpg)

![Page with a team of 25](docs/editor-team.jpg)

7. UEFA, *Equipment Regulations* (2024), [article 10](https://documents.uefa.com/r/kAuxpRxKhaqJDwAnTtB4CQ/_xmVDZGRigAabXoSDMpTsw) (numbers), [article 14](https://documents.uefa.com/r/kAuxpRxKhaqJDwAnTtB4CQ/2dWICY3_T9o~YJ2WnRZ3VA) (crests) and [article 54](https://documents.uefa.com/r/kAuxpRxKhaqJDwAnTtB4CQ/vSisGTV0rni~xadRa23HGw) (contrast).
8. IFAB, *Laws of the Game 2026/27*, [Law 4](https://www.thefa.com/-/media/files/thefaportal/governance-docs/laws-of-the-game/2026-27/law-4-the-players-equipment.ashx).

## Codes and traits

New faces have an `SF7` code, players and other people alike: it says inside which of them it is. On top of the catalog (head, nose, hairstyle, ...) it stores 26 continuous traits from 0 to 100: shades of skin, eyes and hair, pores, moles, redness, dark circles, length, untidiness, waves and frizz of the hair, density of the brows and lashes, patchiness of the beard, sagging, fullness, asymmetry, distinctiveness, and more (`Trait::ALL`).

`SF2` and `SF1` codes of the original project still give exactly the same face. "Add finer traits" in the editor, or `Profile::enriched`, turns one into an `SF3` face, which keeps its head shape. `SF4` and `SF6` faces use the 170 head shapes of the model instead of the first 32, and `SF6` ones have the build of an athlete; saved `SF3`, `SF4` and `SF5` codes still load and keep their head shape and measures, with the newer skin, eyes, hair, glasses, light and expressions. `Profile::classic` generates faces like the original did, and `Profile::new` generates the new ones, so the same seed or name gives a different face than before; save codes, not names. An `SF7` code is an `SF6` one with up to 110 more characters for the options below (`Extra::ALL`, changed with `Profile::with_extra`), without the last ones that are zero; with all of them at zero, it stays an older code with the same picture. Versions of this program before `SF7` cannot read those codes.

A face can also be touched by hand, with "Shape of the face" in the editor or `with_extra`, and its code keeps that: `Extra::Average` takes away up to 100 % of what the seed makes different from an average face, `Extra::EyeSize` makes the eyes up to 40 % larger, lids and all, and 19 measures (`Extra::measures`: width and height of the face, jaw, chin, eyes, brows, nose, mouth and ears) go to where they are told, from -1.9 to 1.9 standard deviations from the average (`Extra::of_measure`). Faces made by chance have none of them, and their codes stay the same.

There are 32 hairstyles, here on the same face. Each player wears them with a different length, volume and hairline:

![The 32 hairstyles](docs/hairstyles.jpg)

New players can also have tattoos on arms, calf and neck, vitiligo, scars in five places, baldness in degrees of the Norwood scale, dyed or streaked hair, sideburns, four more beards and a beard of its own color, earrings, a headband, and sunglasses:

![Marks and accessories up close, and tattoos on the arms](docs/marks.jpg)

Tattoos (34 % of the players, never under 18), vitiligo (0.67 %) and baldness follow published counts; the other shares are choices of this generator. `docs/plan-variedad.md`, in Spanish, lists them all with their sources.

Masculine, feminine and neutral new faces also differ in shape: jaw, chin, brows, nose, lips, neck and shoulders.

Glasses come in five models, and players sometimes wear a cap, a knitted hat, a bucket hat or a trilby, with their hair pressed under it. The seed chooses the model of the glasses and the colors; faces with saved codes stay without a hat:

![Five pairs of glasses and five ways to wear a hat](docs/accessories.jpg)

The expression (`Expression::ALL`) and the direction of the eyes (`Gaze::ALL`) belong to the picture. Without a choice, each player has its usual expression and looks into the camera:

![Neutral, alert, soft, focused, smile, angry, sad and tired](docs/expressions.jpg)

Expressions are made of 68 movements of the face, with the names of the OpenXR extension `XR_ANDROID_face_tracking`: `Expression::Own(Muscles)` mixes them freely, and "Muscles of the face" in the editor has a slider for each one. `Expression::alive` adds what a face does by itself: it blinks, and talks when it is `Talking`.

The place and the lens also belong to the picture, not to the face. Photographs of real places light the faces, except classic ones, and are the background outdoors. The stadium at night is a daytime photograph made dark, with drawn floodlights, lamps and boards:

![The six places: studio, passport, stadium, daylight, overcast and sunset](docs/places.jpg)

## In a game

```toml
[dependencies]
bevy_face = { path = "../face-generator-rust/crates/bevy_face" }
```

```rust
app.add_plugins((DefaultPlugins, FacePlugin));

fn show(mut commands: Commands, mut portraits: ResMut<Portraits>, mut images: ResMut<Assets<Image>>) {
    let profile = Profile::from_text("Player name", 24, Presentation::Neutral);
    let code = profile.to_string(); // save this; `code.parse()` loads it back
    let portrait = Portrait::new(profile)
        .in_light(Lighting::Stadium) // studio by default
        .looking(Gaze::Left); // into the camera by default
    let image = portraits.request(&mut images, portrait);
    commands.spawn(Sprite::from_image(image)); // the picture appears shortly after
}
```

Portraits of more than 320 pixels show the clothes of the player down to the chest; `.plain()` gives them a plain shirt instead, which is faster. `Portrait::new(profile).standing(Clothes::Kit, Pose::Waving)` shows the whole player instead, and `Clothes::usual(&profile)` is what goes with each person: a kit for players and clothes for the street for everybody else.

`request_live` and `update` change a portrait that is already on screen. `PortraitReady` tells when a picture has arrived. Try `cargo run -p bevy_face --example window`.

## As models for a game

A portrait is a picture. `face-app export` makes 3D models that a game or a 3D program moves and lights itself, one GLB file for each person:

```sh
cargo run --release -p face-app -- export --town yes --count 5 --output models
cargo run --release -p face-app -- export --team 11 --quality game --texture 1024
cargo run --release -p face-app -- export --town yes --quality far --texture 512 --motions walk,sit,chat
cargo run --release -p face-app -- export --town yes --age 20-50 --hair-shape locks --motions all
```

![Three exported people, moving in Blender](docs/models.jpg)

- **Skeleton** of 70 bones with the usual names (`Hips`, `LeftArm`, `RightHandIndex1`...), in meters, standing on the ground and looking along +Z. Two bones in each arm keep shoulders and wrists from twisting, and two more carry the cloth around the legs.
- **Motions**: idle, walk, run, sprint, talk, wave, celebrate and jump (`Motion::USUAL`, those that a model has unless others are asked for). Everybody has their own stride, arms and lean, by seed and age. The figure stays in its place: `extras.speed` of each animation says how fast the game has to move it (m/s) for its feet not to slide, and `extras.loops` whether it repeats.
- **Recorded motions**, with `--motions all` or by their names: seven more ways to walk and run (`stroll`, `amble`, `hurry`, `strut`, `limp`, `stagger`, `jog`), and standing, sitting and talking to others (`wait`, `look-around`, `fidget`, `stretch`, `yawn`, `cough`, `scratch-head`, `touch-hair`, `dust-off`, `crouch`, `chat`, `argue`, `listen`, `nod`, `refuse`, `shrug`, `laugh`, `think`, `show-way`, `calm-down`, `clap`, `knock`, `sit`, `sit-look`). They come from a woman and a man, laid on the size and the legs of each person. For `sit` and `sit-look`, `extras.seat` is the height (m) of the chair that the game puts under them.
- **With things in the hand**: `text`, `call`, `photo`, `drink` and `note`. The model brings the phone, the cup, the notebook and the pen as meshes on the bones of the hands, and each motion shows only its own; fingers close around them on hands of any size.
- **Changes of pace**: `walk-start`, `walk-stop`, `run-start`, `run-stop`, `walk-to-run` and `run-to-walk`. The node `Figure` carries the way that the person goes, as `extras.travels` says (m, to the left and ahead). `extras.speeds` has the speeds at both ends, and `extras.from` and `extras.to` the motion before and after, with the moment (s) of it that fits.
- **Action**: 55 moves, also with their way in `Figure`. Ten are for everybody (`vault-fence`, `leap`, `climb-wall`, `climb-down`, `jump-down`, `roll`, `drop-prone`, `duck-under`, `sneak`, `crawl`). The other 45, of fights, falls and weapons, are only for adults: `--motions all` leaves them out for younger people, and `Exporter::model` gives an error. `extras.hits` says when (s) a blow lands, `extras.partner` which move somebody else has to make, where and how much later, and `extras.obstacle` where the fence, wall or platform has to be and its size: the game puts it there.
- **Face** (`FaceMove::ALL`): `eyeBlinkRight`, `eyeBlinkLeft`, `jawOpen`, `mouthPucker`, `browsUp`, `smile`, `angry`, `sad`, `alert`, `tired`, `eyeSquint`, `eyeWide`, `eyeLookUp`, `eyeLookDown`, `mouthStretch`, `mouthUpperUp`, `mouthLowerDown`, `browDown` and `mouthFrown`, as morph targets from 0 to 1. The eyes turn with the bones `RightEye` and `LeftEye`; `eyeLookUp` and `eyeLookDown` are what their lids do. The motions already blink, talk, smile and move the lids with the eyes.
- **Pictures** of color, relief, and shade, roughness and metal, for the skin and for everything else. Hair, beard and lashes are strips with hairs painted on them; brows are painted on the skin, hair by hair.
- **Hair with volume**, with `--hair-shape locks`: closed locks with a thickness along the hairs of the haircut, up to 21 000 triangles in `high`, 6 200 in `game` and 2 200 in `far`, and fewer strips between them. Braids, curls and hair under 3.5 cm keep their strips.
- `--quality high` has some 55 000 to 85 000 triangles, for close shots, `game` some 25 000, and `far` some 7 000 to 9 000 (up to 11 500 with wire glasses), for the distance. All of them have the same bones, movements of the face and motions. A person takes about 5 seconds and some 20 MB, some 7 MB with `--quality game --texture 1024`, or 3 MB with `--quality far --texture 512`; all the motions of an adult add some 10 MB, and those of a child some 7 MB.

Limits: only for codes of version 7, which all new faces have. In a deep squat a skirt can come through the hem of the shirt. Hair does not swing, and when the head turns far, long hair can touch the neck. In `game` and `far`, some strips of hair come through the side of a hat. Long sleeves hide a part of the handcuffs, which have no chain. The models have been opened in Blender and checked with the glTF validator, not in a game engine.

In Rust, without Bevy, the crate `figure-export` does the same:

```rust
let exporter = Exporter::new(&faces, &bodies, &renderer);
let glb = exporter.model(&profile, &Options::default(), &garments)?;
```

For another kind of file, these are the parts to use:

- `BodyGenerator::rigged` gives a figure that stands straight and its `Rig`: the joints, their parents and turns, and which joints every point of the skin follows. Clothes and hair have no joints of their own: take those of the closest skin.
- `Rig::parts` adds 24 twist bones to the 64 joints, so that arms and legs keep their thickness when they turn; `follows_parts` says which ones the skin follows, and `parts_at` how they turn. An engine without them can use `follows`.
- `BodyGenerator::motion` gives the movement of a pose as frames for that skeleton, and `seconds` how long it takes and whether it repeats. `Frame::ahead` is how far a walker has come, so that the feet do not slide.
- `FaceGenerator::shapes` gives the face moved by each muscle, as shapes to mix in the engine (morph targets).
- `Motion::clip` gives the movements of the exported models, as turns of the joints at 30 moments per second, and `FaceGenerator::moves` how every point of the head moves in them. They are another set than those of `BodyGenerator::motion` and `Muscles`, which move the pictures and films.
- `Renderer::bake` paints color, normals, roughness and shade of any part on a texture; `AtlasPart` says which triangles and where. Hair comes as strands in `Face`.

## Parts

| Crate | Job |
|---|---|
| `face-core` | Codes, editing, and geometry; knows no engine |
| `body-core` | Whole bodies under those heads, their clothes, poses and motions; knows no engine |
| `closet` | Garments made elsewhere: reads their sheets and models |
| `face-render` | Draws portraits on any wgpu device |
| `figure-export` | Whole people as animated GLB models |
| `bevy_face` | The plugin |
| `face-app` | The program |

## Pending

- Phase 8: portraits cached between requests and runs, tried in a test game.
- Phase 9: whole people inside a 3D world from the plugin itself, with the simpler versions that `--quality far` already makes for the distance. The base is there (see "As models for a game").

## Checks

- `cargo test` compares identity, geometry, and pictures of classic faces with recordings of the original, and checks the codes and extremes of the finer traits, the expressions, and the gazes. It also opens exported models and checks that they move without coming apart, that motions repeat without a jump, and that feet do not slide. The tests of pictures, atlases and models need a graphics card. If its driver is not certified for Vulkan, as on Apple computers with Linux, set `WGPU_ALLOW_UNDERLYING_NONCOMPLIANT_ADAPTER=1`.
- `node reference/generate.mjs` and `node reference/meshes.mjs` record identity and geometry again.
- `uv run reference/capture.py` takes the 50 pictures in `reference/images` again (about 4 minutes; `--part 1/10` takes five).

Recorded from `face-generator` commit `ef3a0a0`. The scripts look for that project in `/mnt/dev/face-generator`; another path can be given as an argument.

- `tools/build_skin_scan.py` and `tools/build_expressions.py` build the skin images and the added expressions again from their sources; `tools/build_skin_ages.py` does it with the color of the skin at each age, `tools/build_irises.py` with the irises, `tools/build_marks.py` with the numbers, crests and tattoos, `tools/build_places.py` with the photographs of places, `tools/build_brows.py` with the eyebrows, `tools/build_accessories.py` (in Blender) with the glasses and hats, and `tools/build_identities.py` with the head shapes of `SF4`.
- `tools/build_fabrics.py` builds the cloth from its photographs, `tools/build_wrinkles.py` draws the folds of the expressions, and `tools/build_thickness.py` measures how thick the head is at each point.
- `tools/build_body.py` builds the body from Google's GNM Body v4.0, whose head has the same mesh as the generated ones. `tools/fit_body.py` finds the builds and poses that it uses (`tools/body-fits.json`) in ten reference bodies, which are not part of the repository; `tools/body-poses.json` lists the poses. With `--children`, both do the same for children, from four more bodies (`tools/child-fits.json`).
- `tools/build_motions.py` makes the movements of the poses out of `tools/body-motions.json` and the steps of `tools/gait.json`, which `tools/read_gait.py` averages from the recordings of Fukuchi et al.; `tools/build_moves.py` takes the movements of the face from GNM Head v4.0. `tools/read_captures.py` (in Blender) downloads the recordings of `tools/captures.json`, `tools/read_actions.py` the action moves of `tools/actions.json`, and `tools/build_captures.py` makes `captures.bin` out of both.
- `tools/build_childhood.py` builds the way back from the face of an adult to that of a child.
- `tools/compare_realism.sh <face-app> <folder> [earlier folder]` takes the pictures of a fixed group of faces (`reference/realism-codes.txt`) up close, small, in every place, with every expression, and as whole players in both clothes and all poses, next to earlier ones, and prints the time and the size of the data. It needs ImageMagick.

## Credits

- Fine skin detail: "Infinite, 3D Head Scan" by Lee Perry-Smith, [CC BY 3.0](https://creativecommons.org/licenses/by/3.0/), modified. Keep this credit in anything that includes the generator; details in `crates/face-render/data/LICENSE-SCAN.txt`.
- Head model, head shapes and expressions: Google GNM Head, Apache-2.0; see `crates/face-core/data/LICENSE-GNM.txt`.
- Body: Google GNM Body v4.0 (preview), Apache-2.0, modified; see `crates/body-core/data/LICENSE-GNM.txt`. Its builds and poses were fitted to fourteen bodies, four of them of children, and their animations made with [Meshy](https://www.meshy.ai) on a paid plan; none of their meshes or textures are included.
- Movements of the face: Google GNM Head v4.0, Apache-2.0, modified; the same license file.
- Steps of walking and running: averages of the recordings by Claudiane A. Fukuchi, Reginaldo K. Fukuchi and Marcos Duarte, [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/), modified: [walking](https://doi.org/10.6084/m9.figshare.5722711) and [running](https://doi.org/10.6084/m9.figshare.4543435). Keep this credit too; details in `crates/body-core/data/LICENSE-MOTIONS.txt`.
- Recorded motions: [Microsoft Rocketbox](https://github.com/microsoft/Microsoft-Rocketbox), MIT, modified; see `crates/body-core/data/LICENSE-CAPTURES.txt`. How they are read, painted brows, the `far` level, the added movements of the face and the shine of eyes and lips in exported models follow [personas-3d](https://github.com/Cdevida/personas-3d) by Cdevida, made from this generator (GPL-2.0).
- Action moves: `NPC/Accion` of personas-3d by Cdevida, modified, made from recordings of the Carnegie Mellon University Graphics Lab in the BVH conversion of B. Hahne (CGSpeed). The data used in this project was obtained from [mocap.cs.cmu.edu](http://mocap.cs.cmu.edu). The database was created with funding from NSF EIA-0196217. It may be included in products that are sold, but not resold directly, even in converted form; see the same license file.
- Touches to a face by hand: `Retoque` in `NPC/generador.patch` of personas-3d by Cdevida (GPL-2.0), modified.
- Shape of the locks of hair, and how hands hold things: `NPC/Taller/pelo`, `NPC/Accion` and `NPC/Cuerpo` of personas-3d by Cdevida, modified.
- Color of the skin at each age: MakeHuman system assets, CC0; see `crates/face-render/data/LICENSE-AGES.txt`.
- Shape of children's heads: MakeHuman body shapes, CC0; see `crates/face-core/data/LICENSE-CHILDHOOD.txt`.
- Eyebrows modelled hair by hair: Mindfront for MakeHuman, CC0; see `crates/face-core/data/LICENSE-BROWS.txt`.
- Glasses and hats: models by Elvaerwyn, punkduck and Mindfront for MakeHuman, [CC BY 3.0](https://creativecommons.org/licenses/by/3.0/) and [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/), modified, and others that are CC0. Keep this credit too; details in `crates/face-core/data/LICENSE-ACCESSORIES.txt`.
- Patterns of the irises: photographs by Thomas Tolkien, Iskra22, Lizapopova143, Cristian Ibarra Santillan and Matt Ming, [CC BY 2.0](https://creativecommons.org/licenses/by/2.0/) and [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/), modified. Keep this credit too; details in `crates/face-render/data/LICENSE-IRISES.txt`.
- Finest pores of several fictional people and lines of the lips: estimated from pictures made with an image generator (Google Gemini); see `crates/face-render/data/LICENSE-MICRO.txt`.
- Garments in `garments/`: made with [Meshy](https://www.meshy.ai) by the author of the project, and made lighter with `tools/import_garment.py`.
- Uniform in `garments/guardia-civil-*`: taken with `tools/import_garment.py` from the people "Bruno" and "Vera" of [personas-3D](https://github.com/Cdevida/personas-3D) by Cdevida, [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/), modified.
- Photographs of places: [Poly Haven](https://polyhaven.com), CC0; see `crates/face-render/data/places/LICENSE.txt`.
- Cloth and leather: photographs from [Poly Haven](https://polyhaven.com), CC0; see `crates/face-render/data/LICENSE-FABRICS.txt`.
- Folds of the expressions, shoes, street clothes, uniforms, helmet, numbers, crests and tattoos: own work. Thickness of the head: derived from Google GNM Head, Apache-2.0.

## License

GPL-2.0-only, inherited from the original. Check the license before distributing a game that includes it.
