//! Which language somebody speaks with Miria. What is said is recognized by
//! her ear; what is written is told by the small words that every sentence
//! has, and by letters that only some languages use.

/// The small words of a language, and those one says to a computer. Words that
/// people everywhere use (stop, ok, hotel) are not here: they say nothing.
const WORDS: [(&str, &str); 11] = [
    ("en", "the and is are what what's who when where why how you your my to of for with it this that do does can could would please turn off me tell about today tomorrow yesterday weather time close thanks thank hello hi good morning evening yes not have has was were will which many much make write show find give an from at be if so am i'm let's need want know think there their they he she we our open on"),
    ("it", "il lo la gli le un una uno di del della dei delle dello degli che chi cosa come quando dove perché perche quanto quanti quanta quante quale quali qual sono sei è ho hai ha abbiamo mi ti si ci vi non per con su da dal dalla nel nella nei alla al allo ai questo questa quello quella oggi domani ieri apri chiudi accendi spegni metti attiva disattiva alza abbassa dimmi fammi raccontami scrivi scrivimi cerca tempo ore ciao grazie buongiorno buonasera sì bene anche più vorrei voglio puoi parlami spiegami mostrami mio mia tuo tua meteo aiutami aiuto adesso"),
    ("es", "el la los las un una unos unas de del que qué quien quién como cómo cuando cuándo donde dónde por porque para con sin es eres soy está estás están hay y me te se mi tu su lo le en al hoy mañana ayer abre cierra enciende apaga pon activa desactiva sube baja dime cuéntame escribe busca tiempo hace hora hola gracias buenos buenas días tardes noches sí bien también más quiero puedes háblame explícame muéstrame cuál cuánto cuántos cuánta ayuda ahora yo"),
    ("fr", "le la les un une des du de que qui quoi comment quand où pourquoi parce est suis sont et je tu il elle nous vous on me te se mon ton son ma ta sa ne pas pour avec sans dans sur au aux ce cette ces aujourd demain hier ouvre ferme allume éteins mets active désactive augmente baisse dis raconte écris cherche temps fait heure bonjour merci salut bonsoir oui bien aussi plus veux peux peut parle explique montre quel quelle quels quelles combien ça qu météo aide maintenant moi"),
    ("de", "der die das den dem des ein eine einen einem einer und oder ist sind bin bist war was wer wie wann wo warum wieviel ich du er sie es wir ihr mich mir dich dir mein meine dein deine nicht kein keine für mit ohne im auf am zu zum zur von vom bei nach heute morgen gestern öffne schließe schalte mach mache stell sag sage erzähl erzähle schreib suche wetter uhr hallo danke guten tag abend ja nein bitte gut auch mehr kannst kann will möchte welche welcher welches viele spät erkläre zeig zeige gibt hilfe jetzt aus ein an"),
    ("pt", "o os as um uma uns umas de do da dos das que quem qual quais como quando onde porque por para com sem é és sou está estás estão há me te se meu minha teu seu sua não em no na nos nas ao hoje amanhã ontem abre abra fecha feche liga ligue desliga põe diz diga conta conte escreve escreva procura procure tempo faz horas olá oi obrigado obrigada bom boa dia tarde noite sim bem também mais quero pode podes fala fale explica explique mostra mostre quanto quantos quantas você vou isso isto ajuda agora eu"),
    ("nl", "de het een en is zijn ben bent wat wie hoe wanneer waar waarom ik jij je u hij zij wij we mijn jouw niet geen voor met zonder op aan van naar bij vandaag morgen gisteren sluit zet maak zeg vertel schrijf zoek weer uur hallo dank goedemorgen ja nee alstublieft ook meer kan kun wil welke hoeveel laat dit dat er te over"),
    ("pl", "co kto jak kiedy gdzie dlaczego jest są jestem na do nie tak to się mnie mi ty ja dziś dzisiaj jutro wczoraj otwórz zamknij włącz wyłącz powiedz napisz szukaj pogoda godzina cześć dzięki dziękuję proszę dzień dobry dla ile która jaka jaki czy mój opowiedz mam"),
    ("ro", "ce cine cum când unde este sunt și în la cu nu da mă te îmi un pe pentru azi astăzi mâine ieri deschide închide pornește oprește spune scrie vremea ora salut mulțumesc bună care cât câte mai vreau poți despre"),
    ("sv", "vad vem hur när var varför är jag du han hon vi min din inte och på med för till från av idag imorgon igår öppna stäng sätt säg skriv sök väder klockan hej tack god ja nej också mer kan vill vilken många det den ett som att berätta om"),
    ("tr", "ne kim nasıl nerede niçin neden bir ve bu şu ben sen biz değil için ile bugün yarın dün aç kapat söyle yaz ara hava saat merhaba teşekkürler evet hayır çok daha var yok mı mi mu kaç hangi bana lütfen anlat"),
];
const LETTERS: [(&str, &str, f32); 17] = [("es", "ñ¿¡", 1.6), ("de", "ß", 1.6), ("de", "äöü", 0.5), ("sv", "äö", 0.3), ("sv", "å", 1.4), ("tr", "ğış", 1.2), ("tr", "öü", 0.3), ("pt", "ãõ", 1.6), ("pt", "ç", 0.4), ("fr", "ç", 0.4), ("fr", "œêûîëï", 0.9), ("fr", "àèù", 0.3), ("it", "èìòàù", 0.4), ("pl", "łżźśćńęą", 1.4), ("ro", "ășțţ", 1.4), ("es", "áíóú", 0.3), ("pt", "áíóúê", 0.3)];

/// The language of what is written, or nothing where it could be any. `now` is
/// the one they have been talking in: another has to be plainer than that one.
pub fn guess(s: &str, now: &str) -> Option<&'static str> {
    if let Some(l) = script(s) { return Some(l); }
    let low = s.to_lowercase().replace('\u{2019}', "'"); let mut n = [0.0f32; WORDS.len()]; let at = |l: &str| WORDS.iter().position(|w| w.0 == l);
    for w in low.split(|c: char| !c.is_alphabetic() && c != '\'').flat_map(|w| { let whole = w.contains('\'') && WORDS[0].1.split(' ').any(|x| x == w); if whole { vec![w] } else { w.split('\'').collect() } }).filter(|w| !w.is_empty()) {
        let who: Vec<usize> = (0..WORDS.len()).filter(|i| WORDS[*i].1.split(' ').any(|x| x == w)).collect(); let v = match who.len() { 1 => 1.0, 2 => 0.45, 3 => 0.2, _ => 0.08 }; for i in who { n[i] += v; }
    }
    for (l, set, v) in LETTERS { if low.chars().any(|c| set.contains(c)) { n[at(l).unwrap()] += v; } }
    if let Some(i) = at(now) { if n[i] > 0.0 { n[i] += 0.3; } }
    let best = (0..n.len()).max_by(|a, b| n[*a].total_cmp(&n[*b]))?; let second = (0..n.len()).filter(|i| *i != best).map(|i| n[i]).fold(0.0, f32::max);
    (n[best] >= 0.95 && n[best] >= second + 0.5).then(|| WORDS[best].0)
}
/// Letters that belong to one language, or to one more than to others.
fn script(s: &str) -> Option<&'static str> {
    let mut n = [0usize; 10]; let mut all = 0; let mut ukr = false;
    for c in s.chars().filter(|c| c.is_alphabetic()) { all += 1; ukr |= "іїєґІЇЄҐ".contains(c); let i = match c as u32 { 0x400..=0x52f => 0, 0x370..=0x3ff => 1, 0x600..=0x6ff | 0x750..=0x77f => 2, 0x590..=0x5ff => 3, 0x900..=0x97f => 4, 0x3040..=0x30ff => 5, 0x4e00..=0x9fff | 0x3400..=0x4dbf => 6, 0xac00..=0xd7af | 0x1100..=0x11ff => 7, 0xe00..=0xe7f => 8, _ => 9 }; n[i] += 1; }
    if n[9] * 2 >= all { return None; } if n[5] > 0 { return Some("ja"); }
    let i = (0..9).max_by_key(|i| n[*i])?; Some([if ukr { "uk" } else { "ru" }, "el", "ar", "he", "hi", "ja", "zh", "ko", "th"][i])
}
/// What she heard in: what the ear says of itself ("auto-detected language: it (p = 0.97)").
pub fn heard(log: &str) -> Option<(String, f32)> { let x = log.split("auto-detected language: ").nth(1)?; let l = x.split_whitespace().next()?; let p = x.split("(p = ").nth(1)?.split(')').next()?.trim().parse().ok()?; Some((l.into(), p)) }
/// Whether the ear is to be believed. A few words are easily taken for a
/// neighbour's, so a language is only changed when it is plain; one that she
/// has no voice for has to be plainer still. What was written down helps: the
/// ear is seldom sure of three words, but the words can tell by themselves (the
/// letters cannot: she writes a noise that she takes for Russian in Russian ones).
pub fn sure(l: &str, p: f32, now: &str, said: &str) -> bool { let ours = crate::models::pack(l).is_some(); l == now || p >= if ours { 0.7 } else { 0.85 } || ours && p >= 0.4 && script(said).is_none() && guess(said, now) == Some(l) }

/// The names of languages in English, which is what she says when she cannot speak one.
const NAMES: &str = "en English it Italian es Spanish fr French de German pt Portuguese nl Dutch pl Polish ro Romanian sv Swedish tr Turkish ru Russian uk Ukrainian el Greek ar Arabic he Hebrew hi Hindi ja Japanese zh Chinese ko Korean th Thai da Danish no Norwegian fi Finnish cs Czech sk Slovak hu Hungarian bg Bulgarian hr Croatian sr Serbian sl Slovenian ca Catalan gl Galician eu Basque vi Vietnamese id Indonesian fa Persian ur Urdu sq Albanian bn Bengali ta Tamil et Estonian lv Latvian lt Lithuanian is Icelandic mk Macedonian";
pub fn name(l: &str) -> Option<&'static str> { let mut w = NAMES.split(' '); while let (Some(c), Some(n)) = (w.next(), w.next()) { if c == l { return Some(n); } } None }

#[cfg(test)]
mod tests { use super::*;
    #[test] fn what_is_written() {
        for (l, s) in [("en", "What's the weather like today?|Turn on dark mode|Tell me a story|How are you?|thanks|Who won the last Grand Prix?"), ("it", "Che tempo fa oggi?|Apri Note|Ciao|Come stai?|Raccontami una storia|Qual è la capitale della Francia?|grazie|Perché il cielo è blu?|Attiva la modalità scura|l'ultimo libro che ho letto"),
            ("es", "¿Qué tiempo hace hoy?|Hola|Cuéntame un cuento|¿Quién eres?|Abre Notas por favor, gracias|¿Cuál es la capital de Francia?|Activa el modo oscuro"), ("fr", "Quel temps fait-il aujourd'hui ?|Bonjour|Raconte-moi une histoire|Où est la gare ?|Ouvre les notes|Merci beaucoup|Quelle heure est-il ?"),
            ("de", "Wie ist das Wetter heute?|Hallo, wie geht es dir?|Erzähl mir eine Geschichte|Öffne die Notizen|Danke|Was ist die Hauptstadt von Frankreich?|Schalte den Dunkelmodus ein"), ("pt", "Como está o tempo hoje?|Olá|Conta-me uma história|Quem és tu?|Abre as notas|Obrigado|Qual é a capital da França?|Você pode me ajudar?"),
            ("nl", "Hoe is het weer vandaag?|Vertel me een verhaal"), ("pl", "Jaka jest dziś pogoda?"), ("sv", "Hur är vädret idag?"), ("ru", "Какая сегодня погода?"), ("uk", "Яка сьогодні погода? Дякую, її"), ("ja", "今日の天気はどうですか"), ("zh", "今天天气怎么样"), ("ar", "كيف حالك"), ("ko", "안녕하세요"), ("el", "Καλημέρα")] {
            for s in s.split('|') { for now in ["en", "it", "de"] { assert_eq!(guess(s, now), Some(l), "{s} ({now})"); } }
        }
        for s in ["Notes", "ok", "12 * 7", "Roma", "", "Spotify", "😀", "Taylor Swift"] { for now in ["en", "it", "pt"] { assert!(guess(s, now).is_none_or(|g| g == now), "{s} ({now}): {:?}", guess(s, now)); } }
    }
    #[test] fn what_is_heard() {
        assert_eq!(heard("whisper_full_with_state: auto-detected language: it (p = 0.971000)\n\n"), Some(("it".into(), 0.971))); assert_eq!(heard("nothing"), None);
        assert!(sure("it", 0.3, "it", "") && sure("it", 0.9, "en", "") && !sure("it", 0.5, "en", "Notes") && !sure("nl", 0.8, "en", "") && sure("nl", 0.95, "en", "")); assert!(sure("es", 0.45, "it", " ¿Qué hora es?") && sure("pt", 0.56, "en", " Que horas são?") && !sure("ru", 0.43, "it", " СИ, ГРАТЬСЯ!") && !sure("it", 0.2, "en", " Che ore sono?")); assert_eq!((name("it"), name("nl"), name("xx")), (Some("Italian"), Some("Dutch"), None));
        for w in WORDS { assert!(name(w.0).is_some()); }
    }
}
