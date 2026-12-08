//! «Почему?» (Y7): всё необычное прямо сейчас — что, почему, что сделать — одним списком. Лаунчер показывает его на
//! «why»/«почему»; строка открывает место, где это меняют. Источник — состояние шелла и находки здоровья (health.rs).
// i18n: tf! (ru, en, pt)

use crate::app::State;

#[derive(Clone, Debug, PartialEq)]
pub struct Reason {
    pub what: String,
    pub why: String,
    pub fix: String,
    /// куда ведёт строка: «popup X» — всплывашка бара, иначе вкладка настроек
    pub go: &'static str,
    pub icon: &'static str,
}

/// слова, на которые лаунчер показывает список (на всех языках интерфейса)
pub const WORDS: &[&str] = &["why", "почему", "чому", "porque", "por que", "porquê", "warum", "pourquoi", "por qué", "dlaczego", "لماذا"]; // i18n-ok

/// что сейчас необычно; пустой список — всё как обычно
pub fn reasons(st: &State) -> Vec<Reason> {
    let mut v = vec![];
    let r = |what: String, why: String, fix: String, go: &'static str, icon: &'static str| Reason { what, why, fix, go, icon };
    if st.audio.ready && st.audio.muted {
        v.push(r(crate::tf!("звук выключен", "sound is muted", "o som está mudo"), crate::tf!("выход звука выключен", "the sound output is muted", "a saída de som está muda"), crate::tf!("правый щелчок по значку звука", "right-click the sound icon", "clique direito no ícone de som"), "popup sound", "vol"));
    }
    if st.audio.ready && st.audio.mic_muted {
        v.push(r(crate::tf!("микрофон выключен", "the microphone is muted", "o microfone está mudo"), crate::tf!("вход звука выключен: вас не слышно", "the sound input is muted: nobody hears you", "a entrada de som está muda: ninguém ouve você"), crate::tf!("всплывашка звука → микрофон", "sound popup → microphone", "popup de som → microfone"), "popup sound", "mic"));
    }
    if crate::notif::dnd_on(&st.set) {
        let why = if st.set.dnd {
            crate::tf!("включено рукой: карточки молчат", "switched on by hand: cards stay quiet", "ligado à mão: os cartões ficam em silêncio")
        } else {
            crate::tf!("по расписанию с {}:00 до {}:00", "on schedule from {}:00 to {}:00", "programado das {}:00 às {}:00", st.set.dnd_from, st.set.dnd_to)
        };
        v.push(r(crate::tf!("не беспокоить", "do not disturb", "não perturbe"), why, crate::tf!("настройки → уведомления", "settings → notifications", "configurações → notificações"), "notif", "bellx"));
    }
    if st.caffeine.on {
        let why = if st.caffeine.auto {
            crate::tf!("окно на весь экран: экран не гаснет, пока оно открыто", "a full-screen window: the screen stays on while it is open", "uma janela em tela cheia: a tela fica ligada enquanto ela estiver aberta")
        } else if let Some(m) = st.caffeine.left_min() {
            crate::tf!("включено рукой, выключится через {} мин", "switched on by hand, off in {} min", "ligado à mão, desliga em {} min", m)
        } else {
            crate::tf!("включено рукой, без срока", "switched on by hand, no end time", "ligado à mão, sem hora para acabar")
        };
        v.push(r(crate::tf!("экран не гаснет (кофе)", "the screen stays on (caffeine)", "a tela fica ligada (cafeína)"), why, crate::tf!("щелчок по чашке в баре", "click the cup on the bar", "clique na xícara da barra"), "power", "coffee"));
    }
    if st.night.on {
        v.push(r(crate::tf!("ночной свет", "night light", "luz noturna"), crate::tf!("экран теплее, чтобы глаза отдыхали", "the screen is warmer to rest the eyes", "a tela está mais quente para descansar os olhos"), crate::tf!("настройки → ночной свет", "settings → night light", "configurações → luz noturna"), "comfort", "moon"));
    }
    if st.net.loaded && st.net.active.is_empty() {
        let why = if st.net.wifi_present && !st.net.wifi_on {
            crate::tf!("Wi-Fi выключен", "Wi-Fi is off", "o Wi-Fi está desligado")
        } else {
            crate::tf!("ни одно соединение не активно", "no connection is active", "nenhuma conexão está ativa")
        };
        v.push(r(crate::tf!("нет сети", "offline", "sem rede"), why, crate::tf!("значок сети в баре", "the network icon on the bar", "o ícone de rede na barra"), "popup net", "wifi"));
    }
    for f in st.health.iter().filter(|f| f.sev >= crate::health::Sev::Warning) {
        v.push(r(f.what.clone(), f.why.clone(), f.fix.clone(), "diag", "about"));
    }
    v
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_words_are_lower_case_and_unique() {
        let mut w = super::WORDS.to_vec();
        assert!(w.iter().all(|x| x.to_lowercase() == *x));
        w.sort();
        w.dedup();
        assert_eq!(w.len(), super::WORDS.len());
    }
}
