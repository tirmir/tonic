//! Songs for chord + singing practice: traditional Indian tunes with a melody and sargam,
//! and famous modern songs as chord charts only.
//!
//! No lyrics live in this file or anywhere in the app. Learners sing words they know, or
//! paste their own into MY LYRICS (stored outside the repo, see `lyrics.rs`).
//!
//! Chord DSL: tokens `Symbol:beats` (beats in quarter notes, e.g. `Am:2`, `G:1.5`) separated
//! by spaces; `|` ends a bar and every bar must add up to exactly one bar of the time signature.

use crate::music::{spell_chord, SpelledNote, CHORDS};
use crate::score::{Clef, Event, Score, Staff};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Group {
    /// Traditional tune: melody, sargam and chords.
    Traditional,
    /// Famous modern song: chord chart only.
    Famous,
}

pub struct Sect {
    pub name: &'static str,
    pub chords: &'static str,
}

pub struct Melody {
    pub dsl: &'static str,
    /// Key signature (sharps positive).
    pub key: i8,
    /// Sa of the tune, e.g. "C4".
    pub sa: &'static str,
}

pub struct SingSong {
    pub id: &'static str,
    pub title: &'static str,
    pub by: &'static str,
    /// Key taught, original key and any capo/transpose hint.
    pub key_note: &'static str,
    /// The key the chart is written in ("C", "Am"): what TRANSPOSE moves from.
    pub key: &'static str,
    pub bpm: f32,
    pub time: (u8, u8),
    pub blurb: &'static str,
    pub group: Group,
    pub melody: Option<Melody>,
    pub sections: &'static [Sect],
    /// Non-empty when the chart rests on one site or on estimates: shown to the learner.
    pub caution: &'static str,
}

const ONE_SITE: &str = "ONE CHART SITE ONLY. CHECK IT BY EAR";

pub const SONGS: &[SingSong] = &[
    // ---- traditional tunes (public domain; no lyrics) ------------------------------------------
    // Sources (notation cross-checked): https://www.nios.ac.in/media/documents/Hindustani_Music_242/hindustanimusicpracticalbook2/ch_HMB2-7.pdf
    //   https://synthesizernotes.com/jana-gana-mana-piano.html  https://piano-keyboard-guide.com/jana-gana-mana-piano-notes-very-easy-piano-tutorial/amp
    // Tune by Rabindranath Tagore (d. 1941): Indian copyright (life+60) ended 2001. Only the first line (bars 1-4)
    // is used; rhythm simplified. No later arrangement (Murrill, INA, band) was used.
    SingSong {
        id: "jana",
        title: "Jana Gana Mana",
        by: "Tune by Rabindranath Tagore (1911)",
        key_note: "KEY OF C  ·  SA = C",
        key: "C",
        bpm: 100.0,
        time: (4, 4),
        blurb: "A stately hymn-like tune that opens with a long run of one repeated note, then steps up and settles back home. This is the first line only.",
        group: Group::Traditional,
        melody: Some(Melody {
            dsl: "C4e D4e E4e E4e E4e E4e E4e E4e | E4q E4e E4e D4e E4e F4q | E4q E4e E4e D4q D4e D4e | B3e D4e C4h C4q",
            key: 0,
            sa: "C4",
        }),
        sections: &[Sect { name: "FIRST LINE", chords: "C:4 | C:2 G:2 | C:2 G:2 | G:1 C:3" }],
        caution: "",
    },
    // Sources: https://hitxp.com/keyboard-music-notes/hindi-songs/ram-dhun-raghupati-raghava-raja-ram-flute-piano/
    //   https://notesandsargam.com/raghupati-raghav-rajaram/  https://sairhythms.sathyasai.org/song/raghupathi-raghava-raja-ram
    //   https://sangeetbook.com/raghupati-raghav-raja-ram-sargam-notes/  https://en.wikipedia.org/wiki/Raghupati_Raghava_Raja_Ram
    // Traditional ram dhun in the tune set by Vishnu Digambar Paluskar (d. 1931; Indian copyright ended 1991).
    // Rhythm is simplified to even eighths: check phrasing by ear.
    SingSong {
        id: "raghupati",
        title: "Raghupati Raghava Raja Ram",
        by: "Traditional bhajan (Paluskar's tune)",
        key_note: "KEY OF C  ·  SA = C",
        key: "C",
        bpm: 92.0,
        time: (4, 4),
        blurb: "The best-loved ram dhun: a gentle, devotional tune in the Desh family with a little rising lift in the middle. Even eighth notes make it easy to count.",
        group: Group::Traditional,
        melody: Some(Melody {
            dsl: "G3e C4e C4e C4e C4e D4e C4e B3e | A3e A3e B3e D4e D4e F4e E4e F4e | D4e Eb4e D4e C4e Bb3e A3e A3e D4e | C4h rh | C4e E4e E4e E4e E4e D4e C4e D4e | E4e F4e E4e F4e D4e D4e F4e G4e | Ab4e G4e F4e Eb4e D4e C4e rq",
            key: 0,
            sa: "C4",
        }),
        sections: &[
            Sect { name: "LINE 1", chords: "C:4 | Am:2 Dm:2 | Dm:2 Bb:2 | C:4" },
            Sect { name: "LINE 2", chords: "C:4 | C:2 Dm:2 | Fm:2 G:2" },
        ],
        caution: "RHYTHM SIMPLIFIED. CHECK THE PHRASING BY EAR",
    },
    // ---- famous songs: chords only ----------------------------------------------------------------
    // Sources: https://www.guitartabsexplorer.com/nepathya/resham-chords
    //   https://nepsongchords.blogspot.com/2021/02/resham-guitar-chords-nepathya-easy.html (sites differ by a tone; taught in G)
    SingSong {
        id: "resham",
        title: "Resham",
        by: "Nepathya",
        key_note: "TAUGHT IN G  ·  ORIGINAL A (OR B): TRANSPOSE DOWN 2",
        key: "G",
        bpm: 100.0,
        time: (4, 4),
        blurb: "A folk-rock favourite built on three friendly chords that circle home. Strum it or hold it, and let the voice carry the tune.",
        group: Group::Famous,
        melody: None,
        sections: &[
            Sect { name: "INTRO", chords: "G:4 | G:4" },
            Sect { name: "VERSE", chords: "G:4 | G:2 Am:2 | D:2 G:2 | G:4 | G:2 Am:2 | D:2 G:2 | Am:2 D:2 | D:2 G:2" },
            Sect { name: "OUTRO", chords: "G:4" },
        ],
        caution: "TEMPO IS AN ESTIMATE",
    },
    // Source (one site): https://www.guitartabsexplorer.com/1974-ad/samjhi-baschhu-chords ; key listing also at
    //   https://tabs.ultimate-guitar.com/tab/1974-ad/samjhi-baschu-chords-2094873 (metadata only)
    SingSong {
        id: "samjhi",
        title: "Samjhi Baschu",
        by: "1974 AD",
        key_note: "TAUGHT IN D  ·  ORIGINAL E: TRANSPOSE DOWN 2",
        key: "D",
        bpm: 80.0,
        time: (4, 4),
        blurb: "A rock ballad with one borrowed chord that gives it a wistful turn. Skip the B♭ and play G if it feels fiddly.",
        group: Group::Famous,
        melody: None,
        sections: &[
            Sect { name: "VERSE", chords: "D:4 | Em:2 F#m:2 | G:2 Bb:2 | A:2 A7:2 | D:4 | Em:2 F#m:2 | G:4 | A:4" },
            Sect { name: "CHORUS", chords: "A:2 G:2 | A:2 G:2 | F#:2 Bm:2 | A7:2 D:2" },
        ],
        caution: ONE_SITE,
    },
    // Source (one site, two URLs): https://www.guitartabsexplorer.com/narayan-gopal/yo-samjhine-man-chords
    SingSong {
        id: "yosamjhine",
        title: "Yo Samjhine Man Chha",
        by: "Narayan Gopal",
        key_note: "TAUGHT IN C  ·  ORIGINAL E♭ (CAPO 3 ON C SHAPES)",
        key: "C",
        bpm: 70.0,
        time: (4, 4),
        blurb: "A slow, tender ballad from the golden age of Nepali geet. Let each chord ring and breathe.",
        group: Group::Famous,
        melody: None,
        sections: &[
            Sect { name: "CHORUS", chords: "C:2 Dm:2 | C:2 G:2 | C:1 Em:1 C:2 | C:2 Dm:2 | C:2 G:2 | C:1 Em:1 C:2" },
            Sect { name: "VERSE", chords: "C:2 Am:2 | Em:2 C:1 Em:1 | Bb:2 F:2 | C:2 G:1 C:1" },
        ],
        caution: ONE_SITE,
    },
    // Sources: https://ukulele-tabs.com/uke-songs/ani-choying-drolma/phool-ko-aankha-maa-uke-tab-83982.html ;
    //   key/tempo listing only: https://paidtabs.com/search/phool_ko_aakhama_chords_tabs_sheet_music
    SingSong {
        id: "phool",
        title: "Phool Ko Aankha Ma",
        by: "Ani Choying Drolma",
        key_note: "TAUGHT IN C  ·  ORIGINAL C♯ OR D: TRANSPOSE DOWN 1-2",
        key: "C",
        bpm: 70.0,
        time: (4, 4),
        blurb: "A quiet, flowing song for slow arpeggios. The C, D minor and G chords keep rocking back to rest.",
        group: Group::Famous,
        melody: None,
        sections: &[
            Sect { name: "INTRO", chords: "Am:2 Em:2 | C:2 Dm:2 | Dm:2 C:2 | G:2 C:2" },
            Sect { name: "VERSE", chords: "C:2 Dm:2 | C:2 Dm:2 | Am:2 C:2 | G:2 C:2 | C:2 F:2 | C:2 Dm:2 | Dm:2 C:2 | G:2 C:2" },
        ],
        caution: ONE_SITE,
    },
    // Source (one site, two URLs): https://www.guitartabsexplorer.com/bipul-chettri/rail-garee-crd
    SingSong {
        id: "railgaree",
        title: "Rail Garee",
        by: "Bipul Chettri",
        key_note: "TAUGHT IN G  ·  ORIGINAL KEY G",
        key: "G",
        bpm: 100.0,
        time: (4, 4),
        blurb: "A travelling, strummy song on G, D and C, one chord to a bar. A good first one to keep steady.",
        group: Group::Famous,
        melody: None,
        sections: &[
            Sect { name: "VERSE", chords: "G:4 | D:4 | C:4 | G:4 | D:4 | C:4" },
            Sect { name: "VERSE 2", chords: "Em:4 | D:4 | C:4 | G:4" },
            Sect { name: "CHORUS", chords: "G:4 | G:4 | C:4 | G:4 | G:4 | C:4 | G:4 | D:4" },
        ],
        caution: ONE_SITE,
    },
    // Sources: https://www.guitartabsexplorer.com/aashiqui-2/tum-hi-ho-chords ,
    //   https://guitartabs.cc/tabs/m/misc_soundtrack/aashiqui_2_tum_hi_ho_crd.html (sites differ on one verse chord; first used)
    SingSong {
        id: "tumhiho",
        title: "Tum Hi Ho",
        by: "Arijit Singh (Aashiqui 2)",
        key_note: "TAUGHT IN A MINOR  ·  ORIGINAL F MINOR: TRANSPOSE UP 4",
        key: "Am",
        bpm: 66.0,
        time: (4, 4),
        blurb: "A slow, big-hearted piano ballad. One chord to a bar, so there is time to listen.",
        group: Group::Famous,
        melody: None,
        sections: &[
            Sect { name: "INTRO", chords: "Am:4 | Am:4" },
            Sect { name: "VERSE", chords: "Am:4 | F:4 | G:4 | Em:2 F:2" },
            Sect { name: "CHORUS", chords: "Am:4 | Dm:4 | G:4 | Em:2 F:2" },
            Sect { name: "INTERLUDE", chords: "Am:4 | Em:4 | Dm:4 | Am:4" },
            Sect { name: "BRIDGE", chords: "G:2 C:2 | E:2 F:2 | G:4" },
        ],
        caution: "TEMPO IS AN ESTIMATE",
    },
    // Sources: https://www.guitartabsexplorer.com/misc-soundtrack/kal-ho-naa-ho-title-song-chords ,
    //   https://www.hooktheory.com/theorytab/view/shankar-ehsaan-loy/kal-ho-naa-ho (key and tempo)
    SingSong {
        id: "kalhonaaho",
        title: "Kal Ho Naa Ho",
        by: "Sonu Nigam (Shankar-Ehsaan-Loy)",
        key_note: "TAUGHT IN C  ·  ORIGINAL D♭: TRANSPOSE DOWN 1",
        key: "C",
        bpm: 90.0,
        time: (4, 4),
        blurb: "A warm, flowing title song with a simple I-vi-IV feel. The modulating bridge is left out.",
        group: Group::Famous,
        melody: None,
        sections: &[
            Sect { name: "INTRO", chords: "F:2 G:2 | C:4" },
            Sect { name: "VERSE", chords: "C:2 Am:2 | C:2 Am:2 | F:2 C:2 | F:1 G:1 C:2" },
            Sect { name: "VERSE B", chords: "G:2 Dm:2 | G:1 F:1 C:2 | G:2 Dm:2 | G:1 F:1 C:2" },
            Sect { name: "CHORUS", chords: "F:2 C:2 | F:1 G:1 C:2" },
        ],
        caution: "",
    },
    // Sources: https://www.guitartabsexplorer.com/misc-soundtrack/jo-jeeta-wohi-sikandar---pehla-nasha-chords ,
    //   https://www.guitartabsexplorer.com/misc-soundtrack/jo-jeeta-wohi-sikandar---pehela-nasha-chords ,
    //   https://chordu.com/chords-tabs-pehla-nasha-cover-by-amrita-nayak-jo-jeeta-wohi-sikandar-id_ue_YwF5f6eA
    SingSong {
        id: "pehlanasha",
        title: "Pehla Nasha",
        by: "Udit Narayan & Sadhana Sargam (Jo Jeeta Wohi Sikandar)",
        key_note: "TAUGHT IN F  ·  ORIGINAL KEY F",
        key: "F",
        bpm: 100.0,
        time: (4, 4),
        blurb: "A breezy, light 90s tune on F, C, D minor and B♭: the classic I-V-vi-IV set.",
        group: Group::Famous,
        melody: None,
        sections: &[
            Sect { name: "VERSE", chords: "F:2 C:2 | Dm:2 Bb:2 | C:4 | F:4 | F:2 C:2 | Dm:2 Bb:2 | C:4 | C:4" },
            Sect { name: "INTERLUDE", chords: "F:1 Dm:1 Bb:1 C:1 | F:4" },
            Sect { name: "CHORUS", chords: "F:2 Dm:1 C:1 | F:2 Dm:1 C:1 | Bb:2 F:2 | Bb:2 C:2 | Bb:2 F:1 C:1 | F:2 Dm:1 C:1 | C:4 | F:4" },
        ],
        caution: "TEMPO IS AN ESTIMATE",
    },
    // Sources: https://guitartabsexplorer.com/misc-soundtrack/dilwale-dulhania-le-jayenge---tujhe-dekha-to-chords ,
    //   https://spinchord.blogspot.com/2023/02/tujhe-dekha-to-ye-jana-sanam-chords.html
    SingSong {
        id: "tujhedekha",
        title: "Tujhe Dekha To Yeh Jaana Sanam",
        by: "Kumar Sanu & Lata Mangeshkar (DDLJ)",
        key_note: "TAUGHT IN E MINOR (RELATIVE OF G)  ·  NO TRANSPOSING",
        key: "Em",
        bpm: 70.0,
        time: (4, 4),
        blurb: "A sweeping romantic classic. Em, G, D and C are all you need.",
        group: Group::Famous,
        melody: None,
        sections: &[
            Sect { name: "VERSE", chords: "Em:2 G:1 Em:1 | G:2 D:2 | Em:2 G:1 Em:1 | G:2 D:2 | Bm:4 | D:2 Em:2" },
            Sect { name: "INTERLUDE", chords: "Em:2 G:2 | C:2 D:2" },
            Sect { name: "VERSE 2", chords: "Em:4 | C:2 Em:2 | Em:4 | C:2 Em:2 | Em:2 D:2 | C:2 Em:2" },
            Sect { name: "OUTRO", chords: "D:4 | Em:4 | D:4 | Em:4" },
        ],
        caution: "TEMPO IS AN ESTIMATE",
    },
    // Sources: https://www.guitartabsexplorer.com/misc-soundtrack/woh-kaun-thi---lag-ja-gale-chords ,
    //   https://chordu.com/chords-tabs-classics-with-sanjeevani-bhelande-lag-ja-gale-lata-mangeshkar-madan-mohan-wo-kaun-thi-id_MFX_hUf5VTQ
    SingSong {
        id: "lagjagale",
        title: "Lag Ja Gale",
        by: "Lata Mangeshkar (Woh Kaun Thi)",
        key_note: "TAUGHT IN G  ·  ORIGINAL ABOUT A♭ (CAPO 1)",
        key: "G",
        bpm: 66.0,
        time: (6, 8),
        blurb: "A slow, swaying waltz of a song in 6/8: count two big pulses to the bar and feel the lilt.",
        group: Group::Famous,
        melody: None,
        sections: &[
            Sect { name: "VERSE", chords: "G:3 | Em:1.5 G:1.5 | Em:1.5 D:1.5 | C:1.5 D:1.5 | G:1.5 Am:1.5 | G:3" },
            Sect { name: "VERSE B", chords: "G:1.5 C:1.5 | Am:1.5 G:1.5 | G:1.5 C:1.5 | Am:1.5 G:1.5" },
        ],
        caution: "TEMPO AND METRE ARE ESTIMATES",
    },
    // Sources: https://www.guitartabsexplorer.com/misc-soundtrack/yeh-jawaani-hai-deewani---kabira-chords ,
    //   https://www.torrins.com/guitar-lessons/kabira-9963
    SingSong {
        id: "kabira",
        title: "Kabira",
        by: "Tochi Raina & Arijit Singh (Yeh Jawaani Hai Deewani)",
        key_note: "TAUGHT IN C  ·  ORIGINAL D: TRANSPOSE DOWN 2",
        key: "C",
        bpm: 80.0,
        time: (4, 4),
        blurb: "A gentle, open-hearted song. Simple triads and one suspended chord keep the feel.",
        group: Group::Famous,
        melody: None,
        sections: &[
            Sect { name: "INTRO", chords: "F:4 | Gsus4:4" },
            Sect { name: "MUKHDA", chords: "C:4 | F:2 Gsus4:2" },
            Sect { name: "VERSE", chords: "F:2 C:2 | F:2 G:2 | Am:2 C:2 | F:2 G:2 | Gsus4:2 F:2 | Am:2 F:2" },
            Sect { name: "CHORUS", chords: "C:2 F:2 | C:2 F:2 | Dm:2 G:2 | Am:2 F:2 | Am:2 F:2 | Dm:2 G:2" },
            Sect { name: "INTERLUDE", chords: "C:4 | C:4" },
        ],
        caution: "TEMPO IS AN ESTIMATE",
    },
    // Sources: https://www.guitartabsexplorer.com/jagjit-singh-Tabs/tum-itna-jo-muskura-rahe-ho-crd.php ,
    //   http://musicguitarstation.blogspot.com/2016/07/guitar-chords-tum-itna-jo-muskura-rahe.html (sites differ on key: E or E-flat sound)
    SingSong {
        id: "tumitna",
        title: "Tum Itna Jo Muskura Rahe Ho",
        by: "Jagjit Singh (Arth)",
        key_note: "TAUGHT IN C  ·  ORIGINAL E♭ OR E: TRANSPOSE DOWN 3-4",
        key: "C",
        bpm: 76.0,
        time: (4, 4),
        blurb: "A slow ghazal-style song that circles four chords. The intro here is only a suggestion.",
        group: Group::Famous,
        melody: None,
        sections: &[
            Sect { name: "INTRO", chords: "C:4 | Am:2 F:2 | G:4 | C:4" },
            Sect { name: "VERSE", chords: "C:2 Am:2 | C:4 | C:2 Am:2 | C:4 | C:1 Am:1 F:1 G:1 | C:4" },
            Sect { name: "CHORUS", chords: "C:2 Am:2 | C:4 | C:1 Am:1 F:1 G:1 | C:4" },
        ],
        caution: "BAR LENGTHS AND INTRO ARE ESTIMATES",
    },
    // Sources: a guitartabsexplorer.com page for this song (capo 3 on C shapes; exact URL not recorded) ,
    //   https://fretbeats.blogspot.com/2016/02/guitar-chords-abhi-na-jao-chhod-kar-hum.html (D shapes, capo 1; both sound in E-flat)
    SingSong {
        id: "abhinajao",
        title: "Abhi Na Jao Chhod Kar",
        by: "Mohammed Rafi & Asha Bhosle (Hum Dono)",
        key_note: "TAUGHT IN C  ·  ORIGINAL E♭: TRANSPOSE DOWN 3",
        key: "C",
        bpm: 76.0,
        time: (3, 4),
        blurb: "A tender duet in a gentle three. Mostly C, G and F, with a little D to lift the ending.",
        group: Group::Famous,
        melody: None,
        sections: &[
            Sect { name: "INTRO", chords: "C:3 | G:3 | C:3 | G:3 | C:3" },
            Sect { name: "VERSE", chords: "C:3 | G:3 | C:3 | C:3 | G:3 | C:3 | F:3 | F:3 | C:3 | G:3 | C:3 | C:3" },
            Sect { name: "VERSE B", chords: "G:3 | C:3 | G:3 | C:3 | G:3 | F:3 | C:3 | D:3 | G:3 | C:3" },
            Sect { name: "CHORUS", chords: "D:3 | G:3 | C:3 | C:3 | G:3 | C:3" },
        ],
        caution: "BAR LENGTHS ARE ESTIMATES. CHECK BY EAR",
    },
    // Source (full chart, one site): https://tabs.ultimate-guitar.com/tab/misc-soundtrack/chennai-express-tera-rastaa-chhodoon-na-chords-1411556
    //   Cross-check (chord set, key E and ~167 bpm count only; page itself blocked, seen via search listing):
    //   https://chordify.net/chords/anusha-mani-amitabh-bhattacharya-songs/tera-rastaa-chhodoon-na-chords
    //   Credits: https://en.wikipedia.org/wiki/Chennai_Express_(soundtrack) (Vishal-Shekhar; Anusha Mani & Amitabh Bhattacharya).
    //   Original key E (E C#m G#m F# B A F#m) moved down 4 to C (E C#m G#m F# B A F#m = C Am Em D G F Dm). Passing chords dropped; bar lengths and tempo (half of 167) estimated.
    SingSong {
        id: "terarasta",
        title: "Tera Rasta Chhodoon Na",
        by: "Anusha Mani & Amitabh Bhattacharya (Chennai Express, 2013; Vishal-Shekhar)",
        key_note: "TAUGHT IN C  ·  ORIGINAL E: TRANSPOSE DOWN 4",
        key: "C",
        bpm: 84.0,
        time: (4, 4),
        blurb: "A bright, steady pop song. A short hook opens it, then one four-chord loop carries the chorus.",
        group: Group::Famous,
        melody: None,
        sections: &[
            Sect { name: "INTRO", chords: "C:2 Am:2 | Em:2 C:2 | C:2 Am:2 | Em:2 C:2 | D:4 | C:2 G:2" },
            Sect { name: "CHORUS", chords: "Am:2 Dm:2 | F:2 C:2 | Am:2 Dm:2 | F:2 C:2" },
            Sect { name: "CHORUS B", chords: "Am:2 Em:2 | F:1 Am:1 C:2 | Am:2 Em:2 | F:1 Am:1 C:2 | F:4 | C:4" },
            Sect { name: "VERSE", chords: "Am:4 | C:2 F:2 | Am:4 | C:2 F:2 | C:4 | Em:4 | F:2 G:2" },
        ],
        caution: "ONE CHART SITE ONLY. CHECK IT BY EAR. TEMPO AND BAR LENGTHS ARE ESTIMATES",
    },
];

pub fn find(id: &str) -> Option<&'static SingSong> {
    SONGS.iter().find(|s| s.id == id)
}

// ------------------------------------------------------------------ chords

#[derive(Clone, Debug, PartialEq)]
pub struct Chord {
    /// Display text with proper accidentals, e.g. "B♭m".
    pub name: String,
    /// Root pitch class 0..12.
    pub root: u8,
    /// Pitch classes of the chord tones.
    pub pcs: Vec<u8>,
    /// Chord tones from the root upwards, root in octave 3 (MIDI 48..60).
    pub midis: Vec<u8>,
}

/// Parse "C", "F#m", "Bb", "Gsus4", "A7", "Cmaj7"...
impl Chord {
    /// The chord's notes with their letter names.
    pub fn spelled(&self) -> Vec<SpelledNote> {
        let at = self.name.chars().take_while(|c| !c.is_ascii_lowercase() && !c.is_ascii_digit()).map(char::len_utf8).sum();
        let (root, symbol) = self.name.split_at(at);
        let root = SpelledNote::parse(&format!("{}3", root.replace('♭', "b").replace('♯', "#")));
        match (root, CHORDS.iter().find(|d| d.symbol == symbol)) {
            (Some(r), Some(d)) => spell_chord(r, d),
            _ => vec![],
        }
    }
}

pub fn parse_chord(sym: &str) -> Option<Chord> {
    let mut it = sym.chars();
    let letter = it.next()?;
    let mut root_txt = letter.to_string();
    let mut rest = &sym[letter.len_utf8()..];
    if let Some(c) = rest.chars().next() {
        if c == '#' || c == 'b' {
            root_txt.push(c);
            rest = &rest[1..];
        }
    }
    let root = SpelledNote::parse(&format!("{root_txt}3"))?;
    let def = CHORDS.iter().find(|d| d.symbol == rest && !matches!(d.symbol, "m7♭5"))?;
    let notes = spell_chord(root, def);
    let name = format!("{}{}", root.pc_name(), def.symbol);
    Some(Chord {
        name,
        root: root.midi().rem_euclid(12) as u8,
        pcs: notes.iter().map(|n| n.midi().rem_euclid(12) as u8).collect(),
        midis: notes.iter().map(|n| n.midi() as u8).collect(),
    })
}

/// Parse a section's chord DSL into bars of (symbol, beats).
pub fn parse_bars(dsl: &str) -> Result<Vec<Vec<(String, f32)>>, String> {
    let mut bars = vec![Vec::new()];
    for tok in dsl.split_whitespace() {
        if tok == "|" {
            bars.push(Vec::new());
            continue;
        }
        let (sym, beats) = tok.split_once(':').ok_or_else(|| format!("missing ':' in {tok:?}"))?;
        let beats: f32 = beats.parse().map_err(|_| format!("bad beats in {tok:?}"))?;
        if beats <= 0.0 {
            return Err(format!("non-positive beats in {tok:?}"));
        }
        bars.last_mut().unwrap().push((sym.to_string(), beats));
    }
    if bars.last().map(|b| b.is_empty()).unwrap_or(false) {
        bars.pop();
    }
    Ok(bars)
}

/// One chord of the whole song, placed on the beat timeline.
#[derive(Clone, Debug)]
pub struct Slot {
    pub sect: usize,
    pub start: f32,
    pub beats: f32,
    pub bar: usize,
    pub chord: Chord,
}

#[derive(Clone, Debug)]
pub struct SectSpan {
    pub name: &'static str,
    pub start: f32,
    pub end: f32,
    pub first_bar: usize,
    pub bars: usize,
}

impl SingSong {
    pub fn bar_len(&self) -> f32 {
        self.time.0 as f32 * 4.0 / self.time.1 as f32
    }

    pub fn slots(&self) -> Vec<Slot> {
        self.slots_in(0)
    }

    /// The chart moved by `shift` semitones.
    pub fn slots_in(&self, shift: i8) -> Vec<Slot> {
        let mut out = Vec::new();
        let mut t = 0.0f32;
        let mut bar = 0usize;
        for (si, s) in self.sections.iter().enumerate() {
            for b in parse_bars(s.chords).unwrap_or_default() {
                for (sym, beats) in b {
                    if let Some(chord) = parse_chord(&crate::transpose::symbol(&sym, self, shift)) {
                        out.push(Slot { sect: si, start: t, beats, bar, chord });
                    }
                    t += beats;
                }
                bar += 1;
            }
        }
        out
    }

    pub fn sect_spans(&self) -> Vec<SectSpan> {
        let mut out = Vec::new();
        let mut t = 0.0f32;
        let mut bar = 0usize;
        for s in self.sections {
            let bars = parse_bars(s.chords).unwrap_or_default();
            let beats: f32 = bars.iter().flatten().map(|x| x.1).sum();
            out.push(SectSpan { name: s.name, start: t, end: t + beats, first_bar: bar, bars: bars.len() });
            t += beats;
            bar += bars.len();
        }
        out
    }

    pub fn total_beats(&self) -> f32 {
        self.sect_spans().last().map(|s| s.end).unwrap_or(0.0)
    }

    /// Sa of a traditional tune, moved with the key.
    pub fn sa_note_in(&self, shift: i8) -> Option<SpelledNote> {
        let sa = self.melody.as_ref().and_then(|m| SpelledNote::parse(m.sa))?;
        Some(crate::transpose::note(sa, self, shift))
    }

    pub fn melody_score(&self) -> Option<Score> {
        self.melody_score_in(0)
    }

    pub fn melody_score_in(&self, shift: i8) -> Option<Score> {
        let m = self.melody.as_ref()?;
        let mut sc = Score::new(Clef::Treble, m.dsl).time(self.time.0, self.time.1).key(m.key);
        if shift != 0 {
            sc.key = m.key + crate::transpose::fifths(self, shift) - crate::transpose::fifths(self, 0);
            for e in &mut sc.staves[0].events {
                for n in &mut e.notes {
                    *n = crate::transpose::note(*n, self, shift);
                }
            }
        }
        Some(sc)
    }

    /// Melody (if any) over block chords on a bass staff: for the waterfall and for tests.
    pub fn full_score(&self) -> Score {
        self.full_score_in(0)
    }

    pub fn full_score_in(&self, shift: i8) -> Score {
        let slots = self.slots_in(shift);
        let chords: Vec<Event> = slots
            .iter()
            .map(|s| Event {
                notes: s.chord.spelled(),
                beats: s.beats,
                fingers: vec![],
            })
            .collect();
        let mut sc = match self.melody_score_in(shift) {
            Some(sc) => sc,
            None => {
                // a treble staff of rests so the chords sit on the left-hand side of the waterfall
                let bl = self.bar_len();
                let bars = (self.total_beats() / bl).round() as usize;
                let rests = (0..bars).map(|_| Event { notes: vec![], beats: bl, fingers: vec![] }).collect();
                let mut s = Score::new(Clef::Treble, "rw").time(self.time.0, self.time.1);
                s.staves[0].events = rests;
                s
            }
        };
        sc.staves.push(Staff { clef: Clef::Bass, events: chords });
        sc
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::songs::check_score;

    #[test]
    fn ids_unique_and_both_groups_present() {
        let mut ids: Vec<&str> = SONGS.iter().map(|s| s.id).collect();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), SONGS.len());
        assert!(SONGS.iter().any(|s| s.group == Group::Traditional));
        assert!(SONGS.iter().filter(|s| s.group == Group::Famous).count() >= 10);
    }

    #[test]
    fn every_chord_symbol_parses_and_bars_are_whole() {
        for s in SONGS {
            let bl = s.bar_len();
            for sec in s.sections {
                let bars = parse_bars(sec.chords).unwrap_or_else(|e| panic!("{} {}: {e}", s.title, sec.name));
                assert!(!bars.is_empty(), "{} {}", s.title, sec.name);
                for (i, b) in bars.iter().enumerate() {
                    let sum: f32 = b.iter().map(|x| x.1).sum();
                    assert!((sum - bl).abs() < 1e-4, "{} {} bar {}: {} beats, want {}", s.title, sec.name, i + 1, sum, bl);
                    for (sym, _) in b {
                        assert!(parse_chord(sym).is_some(), "{}: bad chord {sym}", s.title);
                    }
                }
            }
            let spans = s.sect_spans();
            let bars: f32 = spans.iter().map(|x| x.end - x.start).sum();
            assert!(((bars / bl) - (bars / bl).round()).abs() < 1e-4);
        }
    }

    #[test]
    fn chord_parsing_details() {
        assert_eq!(parse_chord("F#m").unwrap().pcs, vec![6, 9, 1]);
        assert_eq!(parse_chord("Bb").unwrap().name, "B♭");
        assert_eq!(parse_chord("Gsus4").unwrap().pcs, vec![7, 0, 2]);
        assert_eq!(parse_chord("A7").unwrap().pcs.len(), 4);
        assert_eq!(parse_chord("C").unwrap().midis, vec![48, 52, 55]);
        assert!(parse_chord("H").is_none());
        assert!(parse_chord("Cxyz").is_none());
    }

    #[test]
    fn traditional_melodies_have_complete_bars_and_chords_fit() {
        // strong beats whose melody note is not a chord tone, with the reason
        let allow: &[(&str, f32, &str)] = &[];
        for s in SONGS.iter().filter(|s| s.melody.is_some()) {
            let mel = s.melody_score().unwrap();
            check_score(&mel).unwrap_or_else(|e| panic!("{}: {e}", s.title));
            let full = s.full_score();
            check_score(&full).unwrap_or_else(|e| panic!("{} (full): {e}", s.title));
            assert!((mel.total_beats() - s.total_beats()).abs() < 1e-4, "{}: melody and chords differ in length", s.title);
            let slots = s.slots();
            let bl = s.bar_len();
            let mut t = 0.0f32;
            for e in &mel.staves[0].events {
                let in_bar = t % bl;
                let strong = in_bar.abs() < 1e-4 || (in_bar - bl / 2.0).abs() < 1e-4;
                if strong && !e.is_rest() {
                    let slot = slots.iter().find(|sl| sl.start <= t + 1e-4 && t < sl.start + sl.beats - 1e-4).unwrap();
                    let pc = e.notes[0].midi().rem_euclid(12) as u8;
                    let ok = slot.chord.pcs.contains(&pc);
                    let allowed = allow.iter().any(|(id, at, _)| *id == s.id && (at - t).abs() < 1e-4);
                    assert!(ok || allowed, "{}: beat {t} note {} not in {}", s.title, e.notes[0].name(), slot.chord.name);
                }
                t += e.beats;
            }
        }
    }

    #[test]
    fn full_scores_for_the_waterfall_are_consistent() {
        for s in SONGS {
            check_score(&s.full_score()).unwrap_or_else(|e| panic!("{}: {e}", s.title));
        }
    }
}

#[cfg(test)]
mod spelling_tests {
    use super::*;

    #[test]
    fn chords_keep_their_letter_names() {
        let names = |sym: &str| parse_chord(sym).unwrap().spelled().iter().map(|n| n.pc_name()).collect::<Vec<_>>().join(" ");
        assert_eq!(names("C7"), "C E G B♭");
        assert_eq!(names("Bb"), "B♭ D F");
        assert_eq!(names("F#m"), "F♯ A C♯");
        for sym in ["C7", "Bb", "Eb", "Dm"] {
            let c = parse_chord(sym).unwrap();
            assert_eq!(c.spelled().iter().map(|n| n.midi() as u8).collect::<Vec<_>>(), c.midis);
        }
    }
}
