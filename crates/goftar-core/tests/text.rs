use goftar_core::speech::{prepare, Wishes};
use goftar_core::text::markup::{parse, Break, Wish};
use goftar_core::text::phonemes::{for_pokka, read_ipa};
use goftar_core::text::spelling::{drawn_letters, respell, undrawn, Replacement};
use goftar_core::text::{cardinal, normalize, similarity, spoken_numbers, word_places};
use goftar_core::{HeardWord, Language};

fn plain(text: &str) -> String {
    text.to_string()
}
fn for_model(text: &str) -> String {
    prepare(text, &Wishes::default()).unwrap().for_model
}

#[test]
fn arabic_letters_become_persian_ones() {
    assert_eq!(normalize("كتاب علي"), "کتاب علی");
}

#[test]
fn numbers_are_said_in_words() {
    assert_eq!(cardinal(0), "صفر");
    assert_eq!(cardinal(1405), "هزار و چهارصد و پنج");
    assert_eq!(spoken_numbers(&normalize("ساعت ۵ بیا"), Language::Fa), "ساعت پنج بیا");
}

#[test]
fn drawn_out_letters_are_for_the_prosody_and_not_for_the_model() {
    assert_eq!(undrawn("خیلییییی"), "خیلی");
    assert!(drawn_letters("خیلییییی") > 0);
    assert_eq!(drawn_letters("خیلی"), 0);
}

#[test]
fn only_whole_words_get_another_spelling() {
    let kadoo = [Replacement { word: "کدو".into(), spelling: "کَدو".into() }];
    assert_eq!(respell("کدو و کدوی قلقله‌زن", &kadoo), "کَدو و کدوی قلقله‌زن");
}

#[test]
fn similar_texts_are_told_from_other_ones() {
    assert_eq!(similarity("سلام، حالت چطوره؟", "سلام حالت چطوره", Language::Fa), 1.0);
    assert!(similarity("سلام حالت چطوره", "فردا باران می‌بارد", Language::Fa) < 0.6);
}

#[test]
fn tags_are_read_and_taken_out() {
    let marked = parse("صبر کن<break time=\"800ms\"/> <prosody rate=\"50%\" pitch=\"-2st\">آروم</prosody> بیا", plain).unwrap();
    assert_eq!(marked.text, "صبر کن آروم بیا");
    assert_eq!(marked.breaks, [Break { after: 1, seconds: 0.8 }]);
    let wishes: Vec<_> = marked.spans.iter().map(|span| (span.from, span.to, span.wish.clone())).collect();
    assert_eq!(wishes, [(2, 3, Wish::Longer(2.0)), (2, 3, Wish::Semitones(-2.0))]);
}

#[test]
fn a_text_without_tags_may_have_the_characters_of_tags() {
    assert_eq!(parse("۲ &lt; ۳ &amp; ۴", plain).unwrap().text, "۲ < ۳ & ۴");
}

#[test]
fn mistakes_in_tags_are_told() {
    for (text, told) in [
        ("<voice>سلام</voice>", "<voice> is not supported"),
        ("<emphasis>سلام", "<emphasis> is not closed"),
        ("سلام</prosody>", "</prosody> closes nothing"),
        ("سلام<break time=\"soon\"/>", "write 500ms or 0.5s"),
        ("<phoneme ph=\"a\">دو کلمه</phoneme>", "goes around one word"),
    ] {
        let error = parse(text, plain).unwrap_err();
        assert!(error.contains(told), "{text}: {error}");
    }
}

#[test]
fn sounds_take_the_place_of_a_word() {
    assert!(for_model("<phoneme ph=\"kæduje\">کدوی</phoneme> قلقله‌زن").starts_with("/kæduje/ "));
    let wishes = Wishes {
        pronunciations: vec![Replacement { word: "کدوی".into(), spelling: "/kæduje/".into() }],
        ..Wishes::default()
    };
    assert!(prepare("کدوی قلقله‌زن", &wishes).unwrap().for_model.starts_with("/kæduje/ "));
}

#[test]
fn ipa_becomes_tokens_of_pokka() {
    assert_eq!(read_ipa("kæduje").map(|sounds| sounds.len()), Some(6));
    assert_eq!(read_ipa("ک"), None);
    assert!(!for_pokka("/kæduje/ قلقله‌زن").contains('/'));
}

#[test]
fn a_text_needs_a_word() {
    assert!(prepare("؟!…", &Wishes::default()).is_err());
    assert!(prepare("", &Wishes::default()).is_err());
}

#[test]
fn heard_words_are_laid_on_the_words_of_the_text() {
    let words = ["سلام", "حالت", "چطوره"].map(String::from);
    let heard = [("سلام", 0.1, 0.4), ("حالت", 0.8, 1.1), ("چطوره", 1.1, 1.5)];
    let heard: Vec<_> = heard.map(|(text, start, end)| HeardWord { text: text.into(), start, end }).into();
    let places = word_places(&words, &heard, 1.6, Language::Fa).unwrap();
    assert_eq!(places.len(), 3);
    assert!(places.windows(2).all(|two| two[0].0 < two[1].0));
}
