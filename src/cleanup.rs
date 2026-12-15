//! Очистка распознанного текста простыми правилами: заминки, слова-паразиты, повторы.

/// Убираются всегда (кроме звуков-заминок, их узнаёт [`is_hesitation`]).
const ALWAYS: &[&[&str]] = &[&["короче", "говоря"]];

/// Убираются только как вставные: отделены знаками препинания с обеих сторон.
const PARENTHETICAL: &[&[&str]] = &[
    &["это", "самое"],
    &["в", "общем"],
    &["так", "сказать"],
    &["как", "бы"],
    &["короче"],
    &["типа"],
    &["значит"],
    &["вот"],
    &["собственно"],
    &["блин"],
];

/// Перед этими словами запятая нужна и без вырезанного паразита.
const COMMA_BEFORE: &[&str] = &[
    "а",
    "но",
    "что",
    "чтобы",
    "чтоб",
    "если",
    "когда",
    "где",
    "куда",
    "откуда",
    "как",
    "потому",
    "поэтому",
    "зато",
    "однако",
    "хотя",
    "пока",
];

/// Придаточное, начатое одним из этих слов, отделяется запятой.
const SUBORDINATORS: &[&str] = &[
    "когда",
    "если",
    "чтобы",
    "чтоб",
    "хотя",
    "пока",
    "поскольку",
];

/// После этих слов в начале фразы запятая своя, а не из-за паразита.
const INTERJECTIONS: &[&str] = &[
    "да",
    "нет",
    "привет",
    "хорошо",
    "ладно",
    "спасибо",
    "пожалуйста",
    "конечно",
    "слушай",
    "смотри",
    "кстати",
    "например",
];

#[derive(Debug, Clone)]
struct Token {
    lead: String,
    word: String,
    trail: String,
}

impl Token {
    /// Слово в виде, пригодном для сравнения.
    fn key(&self) -> String {
        self.word.to_lowercase().replace('ё', "е")
    }

    fn ends_sentence(&self) -> bool {
        self.trail.contains(is_terminator)
    }

    fn has_break(&self) -> bool {
        self.trail.contains(is_break)
    }
}

fn is_terminator(c: char) -> bool {
    matches!(c, '.' | '!' | '?' | '…')
}

fn is_break(c: char) -> bool {
    is_terminator(c) || matches!(c, ',' | ':' | ';' | '—' | '–' | '(' | ')')
}

fn is_punctuation(c: char) -> bool {
    is_break(c)
        || matches!(
            c,
            '-' | '"' | '\'' | '«' | '»' | '“' | '”' | '„' | '[' | ']'
        )
}

fn tokenize(text: &str) -> Vec<Token> {
    let mut tokens: Vec<Token> = Vec::new();
    let mut pending_lead = String::new();
    for chunk in text.split_whitespace() {
        let body = chunk.trim_start_matches(is_punctuation);
        let word = body.trim_end_matches(is_punctuation);
        if word.is_empty() {
            // отдельно стоящий знак (тире и т. п.) прилипает к предыдущему слову
            match tokens.last_mut() {
                Some(previous) => {
                    previous.trail.push(' ');
                    previous.trail.push_str(chunk);
                }
                None => {
                    pending_lead.push_str(chunk);
                    pending_lead.push(' ');
                }
            }
            continue;
        }
        let mut lead = std::mem::take(&mut pending_lead);
        lead.push_str(&chunk[..chunk.len() - body.len()]);
        tokens.push(Token {
            lead,
            word: word.to_string(),
            trail: body[word.len()..].to_string(),
        });
    }
    tokens
}

/// «э», «ээ», «эм», «мм», «а-а», «ну» и их растяжения.
fn is_hesitation(key: &str) -> bool {
    let letters: Vec<char> = key.chars().filter(|&c| c != '-').collect();
    let Some(&first) = letters.first() else {
        return false;
    };
    let run = letters.iter().take_while(|&&c| c == first).count();
    let rest = &letters[run..];
    match first {
        'э' => rest.iter().all(|&c| c == 'м'),
        'м' | 'а' => rest.is_empty() && run >= 2,
        'н' => run == 1 && !rest.is_empty() && rest.iter().all(|&c| c == 'у'),
        _ => false,
    }
}

/// Сколько слов с начала `tokens` совпало с одним из оборотов.
fn match_phrase(tokens: &[Token], phrases: &[&[&str]]) -> Option<usize> {
    phrases.iter().find_map(|phrase| {
        let n = phrase.len();
        let matches = tokens.len() >= n
            && tokens.iter().zip(phrase.iter()).all(|(t, w)| t.key() == *w)
            && tokens[..n - 1].iter().all(|t| t.trail.is_empty());
        matches.then_some(n)
    })
}

/// Начинается ли последняя часть предложения с подчинительного союза.
fn in_subordinate_clause(kept: &[Token]) -> bool {
    let before_last = kept.len().saturating_sub(1);
    let start = kept[..before_last]
        .iter()
        .rposition(Token::has_break)
        .map_or(0, |i| i + 1);
    kept.get(start)
        .is_some_and(|t| SUBORDINATORS.contains(&t.key().as_str()))
}

/// Нужна ли запятая на месте вырезанного паразита.
fn needs_comma(kept: &[Token], rest: &[Token]) -> bool {
    let next = rest.iter().map(Token::key).find(|k| !is_hesitation(k));
    let Some(next) = next else {
        return false;
    };
    // после самого союза запятой не бывает: «Когда, э-э, он придёт» → «Когда он придёт»
    if kept
        .last()
        .is_some_and(|t| SUBORDINATORS.contains(&t.key().as_str()))
    {
        return false;
    }
    COMMA_BEFORE.contains(&next.as_str())
        || next.starts_with("котор")
        || in_subordinate_clause(kept)
        || kept
            .last()
            .is_some_and(|t| INTERJECTIONS.contains(&t.key().as_str()))
}

/// Чинит знаки вокруг вырезанного: `removed_trail` — то, что стояло после него.
fn repair_punctuation(kept: &mut [Token], removed_trail: &str, rest: &[Token]) {
    let comma_needed = needs_comma(kept, rest);
    // перед предыдущим словом тоже запятая — перечисление: «Яблоки, груши, э-э сливы»
    let in_list = kept
        .len()
        .checked_sub(2)
        .is_some_and(|i| kept[i].trail.ends_with(','));
    let Some(previous) = kept.last_mut() else {
        return;
    };
    if previous.ends_sentence() {
        return;
    }
    let end: String = removed_trail
        .chars()
        .filter(|&c| is_terminator(c))
        .collect();
    if !end.is_empty() {
        trim_pause(&mut previous.trail);
        previous.trail.push_str(&end);
        return;
    }
    if previous.trail.ends_with(',') {
        if !comma_needed && !in_list {
            previous.trail.pop();
        }
    } else if removed_trail.contains(',') && comma_needed && !previous.has_break() {
        previous.trail.push(',');
    }
}

/// Убирает с конца запятые, двоеточия и тире.
fn trim_pause(trail: &mut String) {
    let kept = trail.trim_end_matches([',', ':', ';', '—', '–', ' ']).len();
    trail.truncate(kept);
}

fn capitalize(word: &mut String) {
    // «iPhone» и другие слова со своими заглавными не трогаем
    if word.chars().any(char::is_uppercase) {
        return;
    }
    let mut chars = word.chars();
    if let Some(first) = chars.next() {
        *word = first.to_uppercase().chain(chars).collect();
    }
}

fn remove_fillers(tokens: Vec<Token>) -> Vec<Token> {
    let mut kept: Vec<Token> = Vec::with_capacity(tokens.len());
    // перед текущим словом по исходному тексту стоит знак или начало текста
    let mut opens = true;
    let mut capitalize_next = false;
    let mut i = 0;
    while i < tokens.len() {
        let rest = &tokens[i..];
        // одиночное «м» — тоже заминка, но после числа это метры
        let after_number = kept.last().is_some_and(|t| is_number(&t.key()));
        // единица — если у числа нет знака после: «пять, мм, или» — заминка
        let unit = matches!(rest[0].key().as_str(), "м" | "мм")
            && after_number
            && kept.last().is_some_and(|t| t.trail.is_empty());
        let lone_m = rest[0].key() == "м" && !(after_number && unit);
        let always = if unit {
            None
        } else if lone_m || is_hesitation(&rest[0].key()) {
            Some(1)
        } else {
            match_phrase(rest, ALWAYS)
        };
        let removed = always.or_else(|| {
            let n = match_phrase(rest, PARENTHETICAL)?;
            let closes = rest[n - 1].has_break() || rest.len() == n;
            (opens && closes).then_some(n)
        });

        let Some(n) = removed else {
            let mut token = tokens[i].clone();
            if capitalize_next {
                capitalize(&mut token.word);
                capitalize_next = false;
            }
            opens = token.has_break();
            kept.push(token);
            i += 1;
            continue;
        };

        let at_start = kept.last().is_none_or(Token::ends_sentence);
        if at_start && rest[0].word.starts_with(char::is_uppercase) {
            capitalize_next = true;
        }
        repair_punctuation(&mut kept, &rest[n - 1].trail, &rest[n..]);
        opens = opens || rest[n - 1].has_break();
        i += n;
    }
    kept
}

/// Повтор этих слов осмыслен и сохраняется (список полный; плюс числа).
const REPEATABLE: &[&str] = &["очень", "да", "нет", "еле", "чуть"];

const NUMBER_WORDS: &str = "ноль нуль один одна одно два две три четыре пять шесть семь восемь \
    девять десять одиннадцать двенадцать тринадцать четырнадцать пятнадцать шестнадцать \
    семнадцать восемнадцать девятнадцать двадцать тридцать сорок пятьдесят шестьдесят \
    семьдесят восемьдесят девяносто сто двести триста четыреста пятьсот шестьсот семьсот \
    восемьсот девятьсот тысяча тысячи тысяч миллион миллиона миллионов миллиард миллиарда \
    миллиардов";

fn is_repeatable(key: &str) -> bool {
    REPEATABLE.contains(&key) || is_number(key)
}

/// Число цифрами или словом.
fn is_number(key: &str) -> bool {
    key.chars().any(|c| c.is_ascii_digit()) && !key.chars().any(char::is_alphabetic)
        || NUMBER_WORDS.split_whitespace().any(|w| w == key)
}

/// Идут ли с начала `tokens` два одинаковых оборота по `n` слов.
fn is_repeat(tokens: &[Token], n: usize) -> bool {
    if tokens.len() < 2 * n {
        return false;
    }
    let (first, second) = (&tokens[..n], &tokens[n..2 * n]);
    // между копиями допустима только заминка, но не конец предложения
    let seam = first[n - 1].trail.trim();
    matches!(seam, "" | "," | "..." | "…" | "-" | "—")
        && first.iter().zip(second).all(|(a, b)| a.key() == b.key())
        && first[..n - 1]
            .iter()
            .zip(second)
            .all(|(a, b)| a.trail == b.trail)
        && !first.iter().all(|t| is_repeatable(&t.key()))
}

fn collapse_repeats(mut tokens: Vec<Token>) -> Vec<Token> {
    let mut i = 0;
    while i < tokens.len() {
        match (1..=3).rev().find(|&n| is_repeat(&tokens[i..], n)) {
            // остаётся первая копия со знаком, стоявшим после второй
            Some(n) => {
                tokens[i + n - 1].trail = std::mem::take(&mut tokens[i + 2 * n - 1].trail);
                tokens.drain(i + n..i + 2 * n);
                i = i.saturating_sub(2);
            }
            None => i += 1,
        }
    }
    tokens
}

fn render(mut tokens: Vec<Token>) -> String {
    if let Some(last) = tokens.last_mut() {
        trim_pause(&mut last.trail);
    }
    tokens
        .iter()
        .map(|t| format!("{}{}{}", t.lead, t.word, t.trail))
        .collect::<Vec<_>>()
        .join(" ")
}

/// Убирает заминки, слова-паразиты и повторы, чинит знаки и заглавные.
pub fn clean(text: &str) -> String {
    render(collapse_repeats(remove_fillers(tokenize(text))))
}

/// Текст в том виде, в каком он вставляется: с пробелом на конце, чтобы
/// следующая диктовка не прилипла к точке.
pub fn for_insertion(text: &str) -> String {
    if text.is_empty() {
        String::new()
    } else {
        format!("{text} ")
    }
}
