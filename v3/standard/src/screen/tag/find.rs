//! Finding a place or a word in its list: by its name in the language of the window, in
//! English or in Korean, by its code, and by the other names people have for it.

use crate::catalog::Lang;
use n333_tags::{Entry, List};

/// What people call a place beside the name the list has for it, by its code. English and
/// Korean ones are known in every language.
const CALLED: [(&str, &str); 42] = [
    ("KR", "한국,남한,Korea,Republic of Korea,Corea,Corée,Южная Корея,韓国,韩国,韓國"),
    ("KP", "조선,DPRK"),
    ("US", "아메리카,USA,America,United States of America,EE. UU.,États-Unis,アメリカ,米国,美国,美國"),
    ("GB", "잉글랜드,브리튼,UK,England,Britain,Great Britain,Scotland,Wales,イギリス,英国,英國"),
    ("CN", "중화인민공화국,PRC,中国,中國"),
    ("TW", "중화민국,타이완,Republic of China,ROC,台湾,臺灣,台灣"),
    ("JP", "닛폰,Nippon,日本"),
    ("DE", "도이칠란트,Deutschland"),
    ("NL", "홀란드,화란,Holland"),
    ("TR", "터키,Turkey"),
    ("AE", "UAE,두바이,아부다비,Dubai,Emirates"),
    ("CZ", "체코 공화국,Czech Republic"),
    ("VN", "월남,Viet Nam"),
    ("AU", "오스트레일리아"),
    ("IN", "Bharat,Hindustan"),
    ("RU", "소련,Russian Federation"),
    ("ES", "에스파냐,España"),
    ("TH", "타이"),
    ("CH", "Swiss,Schweiz,Suisse"),
    ("AT", "Österreich"),
    ("GR", "Hellas"),
    ("PH", "필리핀 공화국"),
    ("ZA", "남아공,RSA"),
    ("CD", "DRC,Congo-Kinshasa,자이르"),
    ("CG", "Congo-Brazzaville,콩고 공화국"),
    ("CI", "아이보리코스트,상아 해안,Ivory Coast"),
    ("CV", "Cape Verde"),
    ("SZ", "스와질란드,Swaziland"),
    ("TL", "East Timor,티모르"),
    ("MM", "버마,Burma"),
    ("MK", "마케도니아,Macedonia"),
    ("KG", "키르기즈스탄,Kirghizia"),
    ("GE", "그루지야"),
    ("BY", "백러시아,벨로루시"),
    ("VA", "교황청,Holy See"),
    ("IR", "페르시아,Persia"),
    ("KH", "Kampuchea"),
    ("LK", "실론,Ceylon"),
    ("MO", "Macau"),
    ("SA", "사우디,Saudi,KSA"),
    ("NZ", "Aotearoa"),
    ("EARTH", "지구인,세계인,Terra"),
];

/// The letter `c` is a form of: a search does not need its mark.
const fn bare(c: char) -> char {
    match c {
        'à'..='å' | 'ā' | 'ă' | 'ą' => 'a',
        'ç' | 'ć' | 'ĉ' | 'č' => 'c',
        'ď' | 'đ' => 'd',
        'è'..='ë' | 'ē' | 'ę' | 'ě' => 'e',
        'ĝ' | 'ğ' => 'g',
        'ĥ' => 'h',
        'ì'..='ï' | 'ī' | 'ı' => 'i',
        'ĵ' => 'j',
        'ł' => 'l',
        'ñ' | 'ń' | 'ň' => 'n',
        'ò'..='ö' | 'ø' | 'ō' | 'ő' => 'o',
        'ř' => 'r',
        'ś' | 'ŝ' | 'ş' | 'š' => 's',
        'ù'..='ü' | 'ū' | 'ŭ' | 'ů' | 'ű' => 'u',
        'ý' | 'ÿ' => 'y',
        'ź' | 'ż' | 'ž' => 'z',
        'ё' => 'е',
        '’' => '\'',
        c => c,
    }
}

/// `text` as it is compared: neither case, marks nor spaces tell two names apart.
fn plain(text: &str) -> String {
    text.to_lowercase().chars().filter(|c| !c.is_whitespace()).map(bare).collect()
}

/// What an entry is called in `lang`.
pub(super) const fn name(e: &Entry, lang: Lang) -> &'static str {
    if matches!(lang, Lang::Ko) { e.ko } else { e.en }
}

/// Where `name` stands in the list: in the order of its letters, the single letters after
/// all that is a word. Chinese names have no such order that a program finds in them, and
/// stay as the list has them.
fn order(e: &Entry, lang: Lang) -> (bool, String, u32) {
    let name = name(e, lang);
    let sorts = !matches!(lang, Lang::Hans | Lang::Hant);
    (name.chars().count() == 1 && name.is_ascii(), if sorts { plain(name) } else { String::new() }, e.id)
}

/// The entries `search` names: those it is a whole name of first, then those that begin
/// with it, then the rest, each in the order of the names. All of them for an empty one.
pub(super) fn matches<'a>(list: &'a List, search: &str, lang: Lang) -> Vec<&'a Entry> {
    let s = plain(search);
    let rank = |e: &Entry| {
        let called = CALLED.iter().filter(|(code, _)| *code == e.code).flat_map(|(_, names)| names.split(','));
        let names: Vec<String> = [e.code, e.en, e.ko].into_iter().chain(called).map(plain).collect();
        if names.contains(&s) {
            Some(0)
        } else if names.iter().any(|n| n.starts_with(&s)) {
            Some(1)
        } else {
            names.iter().any(|n| n.contains(&s)).then_some(2)
        }
    };
    let mut hits: Vec<(u8, &Entry)> = list.entries.iter().filter_map(|e| rank(e).map(|r| (r, e))).collect();
    hits.sort_by_cached_key(|(r, e)| (*r, order(e, lang)));
    hits.into_iter().map(|(_, e)| e).collect()
}
