//! Interface languages. The English text is the key, so the code reads normally
//! and a missing translation shows up in English instead of breaking.
//!
//! `tr("...")` translates. `msg("...")` only marks a text that is stored now and
//! translated when it is drawn. A test reads the sources and fails if a marked
//! text has no translation below.
//!
//! Messages sent to Discord stay in English on purpose.

use std::path::PathBuf;
use std::sync::atomic::{AtomicU8, Ordering};

#[derive(Clone, Copy, PartialEq)]
pub enum Lang {
    En,
    Pt,
}

static CURRENT: AtomicU8 = AtomicU8::new(0);

pub fn current() -> Lang {
    if CURRENT.load(Ordering::Relaxed) == 1 { Lang::Pt } else { Lang::En }
}

pub fn set(lang: Lang) {
    CURRENT.store(u8::from(lang == Lang::Pt), Ordering::Relaxed);
}

fn path() -> PathBuf {
    crate::config_path().with_file_name("language.txt")
}

/// English until the user picks another one, like the website.
pub fn load() {
    if std::fs::read_to_string(path()).is_ok_and(|s| s.trim() == "pt") {
        set(Lang::Pt);
    }
}

pub fn save() {
    let _ = std::fs::write(path(), if current() == Lang::Pt { "pt" } else { "en" });
}

pub const fn msg(english: &'static str) -> &'static str {
    english
}

pub fn tr(english: &str) -> &str {
    if current() == Lang::En {
        return english;
    }
    PT.iter().find(|(en, _)| *en == english).map_or(english, |(_, pt)| pt)
}

#[rustfmt::skip]
const PT: &[(&str, &str)] = &[
    // Bottom bar, tray and updates
    ("Check updates", "Verificar atualização"),
    ("Checking\u{2026}", "Verificando\u{2026}"),
    ("Check failed, try again", "Falhou, tentar de novo"),
    ("Up to date", "Atualizado"),
    ("Get v{version}", "Baixar v{version}"),
    ("Minimize to tray", "Minimizar para a bandeja"),
    ("Show / Hide", "Mostrar / Ocultar"),
    ("Quit", "Sair"),

    // Raid Monitor
    ("Monitoring", "Monitorando"),
    ("Not monitoring", "Sem monitorar"),
    ("Game open", "Jogo aberto"),
    ("Game closed", "Jogo fechado"),
    ("Discord: on", "Discord: ligado"),
    ("Discord: off", "Discord: desligado"),
    ("Sound", "Som"),
    ("Play a sound when you enter the same raid", "Tocar um som quando você entrar na mesma raid"),
    ("Test", "Testar"),
    ("Plays the alert sound", "Toca o som do alerta"),
    ("Logs folder", "Pasta de logs"),
    ("Change", "Alterar"),
    ("Browse", "Procurar"),
    ("Steam", "Steam"),
    ("Standalone", "Launcher oficial"),
    ("CURRENT MATCH", "PARTIDA ATUAL"),
    ("LAST MATCH", "ÚLTIMA PARTIDA"),
    ("PREVIOUS MATCH", "PARTIDA ANTERIOR"),
    ("Map", "Mapa"),
    ("Mode", "Modo"),
    ("Profile", "Perfil"),
    ("Time", "Horário"),
    ("EARLIER MATCHES", "PARTIDAS ANTERIORES"),
    ("See all ({n})", "Ver todas ({n})"),
    ("Your next matches will be listed here.", "Suas próximas partidas vão aparecer aqui."),
    ("Match history", "Histórico de partidas"),
    ("The last 10 matches, even from before the game was restarted.", "As últimas 10 partidas, mesmo de antes de o jogo ser reiniciado."),

    // Raid Monitor: status
    ("Waiting\u{2026}", "Aguardando\u{2026}"),
    ("Choose your Tarkov Logs folder above to start.", "Escolha a pasta de logs do Tarkov acima para começar."),
    ("INVALID FOLDER", "PASTA INVÁLIDA"),
    ("This path is not a folder.", "Este caminho não é uma pasta."),
    ("MONITORING", "MONITORANDO"),
    ("No session folder yet. Start the game.", "Ainda não há pasta de sessão. Abra o jogo."),
    ("No application log yet in this session.", "Ainda não há log nesta sessão."),
    ("No raid detected yet.", "Nenhuma raid detectada ainda."),
    ("GAME CLOSED", "JOGO FECHADO"),
    ("Escape from Tarkov is not running.", "O Escape from Tarkov não está aberto."),
    ("IN MENU", "NO MENU"),
    ("Not in a raid. Waiting for the next one.", "Você não está em raid. Aguardando a próxima."),
    ("IN RAID", "EM RAID"),
    ("The same-raid check runs when you enter as SCAV.", "A verificação de mesma raid acontece quando você entra de SCAV."),
    ("SAME RAID", "MESMA RAID"),
    ("DIFFERENT RAID", "RAID DIFERENTE"),
    ("You entered the same raid as your previous PMC match.", "Você entrou na mesma raid da sua última partida de PMC."),
    ("Different raid from your previous PMC match.", "Não é a mesma raid da sua última partida de PMC."),
    ("Your last SCAV was in the same raid as your previous PMC match.", "Seu último SCAV foi na mesma raid da partida de PMC anterior."),
    ("Your last SCAV was in a different raid from your previous PMC match.", "Seu último SCAV não foi na mesma raid da partida de PMC anterior."),

    // Discord
    ("Discord alerts", "Alertas no Discord"),
    ("Send me a private message for every raid", "Enviar uma mensagem privada a cada raid"),
    ("It says the map, the server, if you are PMC or SCAV, and if it is the same raid.", "Ela diz o mapa, o servidor, se você está de PMC ou SCAV e se é a mesma raid."),
    ("1. Join our Discord server", "1. Entre no nosso servidor do Discord"),
    ("The bot can only message people who are in the server.", "O bot só consegue enviar mensagem para quem está no servidor."),
    ("Join the Tarkov.space Discord", "Entrar no Discord do Tarkov.space"),
    ("2. Paste your User ID", "2. Cole o seu ID de usuário"),
    ("In Discord, open Settings > Advanced and turn on Developer Mode. Then right-click your name and choose Copy User ID.", "No Discord, abra Configurações > Avançado e ative o Modo desenvolvedor. Depois clique com o botão direito no seu nome e escolha Copiar ID do usuário."),
    ("Send test", "Enviar teste"),
    ("Send test ({n}s)", "Enviar teste ({n}s)"),
    ("Sending\u{2026}", "Enviando\u{2026}"),
    ("Sent! Check your Discord.", "Enviado! Veja o seu Discord."),
    ("Failed: {error}", "Falhou: {error}"),
    ("Done", "Concluir"),

    // Raid Vision
    ("Display", "Monitor"),
    ("All displays", "Todos os monitores"),
    ("Disconnected display", "Monitor desconectado"),
    ("Not applied", "Não aplicado"),
    ("The display or its driver refused the change.", "O monitor ou o driver recusou a mudança."),
    ("At Windows limit", "No limite do Windows"),
    ("Windows blocks curves this strong, so the closest allowed one is on screen.", "O Windows bloqueia curvas tão fortes. A mais próxima permitida está na tela."),
    ("Normal colors", "Cores normais"),
    ("The monitor is not being changed.", "O monitor não está sendo alterado."),
    ("Applied", "Aplicado"),
    ("These colors are on screen now.", "Estas cores estão na tela agora."),
    ("PRESETS", "PRESETS"),
    ("click to apply", "clique para aplicar"),
    ("New preset", "Novo preset"),
    ("New preset {n}", "Novo preset {n}"),
    ("Creates a preset from the colors on screen", "Cria um preset com as cores que estão na tela"),
    ("Import", "Importar"),
    ("Loads the presets of Gapa / Gamma Panel (gapa.ini)", "Carrega os presets do Gapa / Gamma Panel (gapa.ini)"),
    ("Save changes", "Salvar alterações"),
    ("Undo", "Desfazer"),
    ("All saved", "Tudo salvo"),
    ("Reset colors", "Restaurar cores"),
    ("Back to the monitor's normal colors", "Volta às cores normais do monitor"),
    ("Keep", "Manter"),
    ("Delete", "Excluir"),
    ("Rename", "Renomear"),
    ("Hotkey", "Atalho"),
    ("Press a key\u{2026}", "Aperte uma tecla\u{2026}"),
    ("Click to set", "Clique para definir"),
    ("Click, then press the key. Esc cancels.", "Clique e aperte a tecla. Esc cancela."),
    ("Clear", "Limpar"),
    ("shared key", "compartilhada"),
    ("Windows or another program also uses this key. The preset still works, but that program and the game receive the key too.", "O Windows ou outro programa também usa esta tecla. O preset funciona, mas esse programa e o jogo também recebem a tecla."),
    ("All colors", "Todas as cores"),
    ("Red", "Vermelho"),
    ("Green", "Verde"),
    ("Blue", "Azul"),
    ("Gamma", "Gama"),
    ("Brightness", "Brilho"),
    ("Contrast", "Contraste"),
    ("Drag, or click to type a value", "Arraste, ou clique para digitar um valor"),
    ("Re-apply automatically if the game or Windows resets the colors", "Reaplicar as cores se o jogo ou o Windows desfizer o ajuste"),
    ("Gapa is open and fights for the same hotkeys. Close it to use Raid Vision.", "O Gapa está aberto e disputa os mesmos atalhos. Feche-o para usar a Raid Vision."),
    ("Could not read your profiles: {error}", "Não foi possível ler os seus presets: {error}"),
    ("Could not save your profiles: {error}", "Não foi possível salvar os seus presets: {error}"),
    ("There is already a preset called \"{name}\".", "Já existe um preset chamado \"{name}\"."),
    ("{key} was moved here from \"{name}\".", "{key} saiu de \"{name}\" e veio para este preset."),
    ("Could not read that file: {error}", "Não foi possível ler esse arquivo: {error}"),
    ("No color presets found in that file.", "Esse arquivo não tem presets de cor."),
    ("Imported {n} presets.", "{n} presets importados."),
];

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    const SOURCES: [&str; 5] = [
        include_str!("main.rs"),
        include_str!("monitor.rs"),
        include_str!("theme.rs"),
        include_str!("vision/mod.rs"),
        include_str!("vision/engine.rs"),
    ];

    /// Texts marked with `tr("...")` or `msg("...")`.
    fn marked() -> HashSet<String> {
        let mut found = HashSet::new();
        for source in SOURCES {
            for mark in ["tr(", "msg("] {
                for (at, _) in source.match_indices(mark) {
                    let before = source[..at].chars().next_back().unwrap_or(' ');
                    let rest = source[at + mark.len()..].trim_start();
                    if before.is_alphanumeric() || before == '_' || !rest.starts_with('"') {
                        continue;
                    }
                    let mut text = String::new();
                    let mut chars = rest[1..].chars();
                    while let Some(c) = chars.next() {
                        match c {
                            '"' => break,
                            '\\' => match chars.next() {
                                Some('u') => {
                                    let hex: String = chars.by_ref().skip(1).take_while(|c| *c != '}').collect();
                                    text.extend(u32::from_str_radix(&hex, 16).ok().and_then(char::from_u32));
                                }
                                other => text.extend(other),
                            },
                            c => text.push(c),
                        }
                    }
                    found.insert(text);
                }
            }
        }
        found
    }

    fn placeholders(text: &str) -> Vec<&str> {
        let mut all: Vec<&str> = text.split('{').skip(1).filter_map(|p| p.split('}').next()).collect();
        all.sort();
        all
    }

    #[test]
    fn every_text_on_screen_is_translated_once() {
        let keys: Vec<&str> = PT.iter().map(|(en, _)| *en).collect();
        let marked = marked();
        assert!(marked.len() > 60, "the scan found only {}", marked.len());
        let missing: Vec<_> = marked.iter().filter(|t| !keys.contains(&t.as_str())).collect();
        assert!(missing.is_empty(), "no translation: {missing:#?}");
        let unused: Vec<_> = keys.iter().filter(|k| !marked.contains(**k)).collect();
        assert!(unused.is_empty(), "never used: {unused:#?}");
        assert_eq!(keys.iter().collect::<HashSet<_>>().len(), keys.len(), "repeated key");
    }

    #[test]
    fn translations_keep_placeholders_and_have_no_long_dash() {
        for (en, pt) in PT {
            assert_eq!(placeholders(en), placeholders(pt), "{en}");
            assert!(!format!("{en}{pt}").contains(['\u{2013}', '\u{2014}']), "{en}");
        }
    }
}
