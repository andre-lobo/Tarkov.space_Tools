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
    ("Check failed, try again", "Erro ao verificar, tente de novo"),
    ("Up to date", "Atualizado"),
    ("Get v{version}", "Baixar v{version}"),
    ("Minimize to tray", "Minimizar para a bandeja"),
    ("Show / Hide", "Mostrar / Ocultar"),
    ("Quit", "Sair"),

    // Raid Monitor
    ("Monitoring", "Monitorando"),
    ("Not monitoring", "Monitoramento parado"),
    ("Game open", "Jogo aberto"),
    ("Game closed", "Jogo fechado"),
    ("Discord: on", "Discord: ligado"),
    ("Discord: off", "Discord: desligado"),
    ("Sound", "Som"),
    ("Play a sound when your SCAV joins the raid your PMC was in", "Toca um som quando o seu SCAV entra na raid em que o seu PMC estava"),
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
    ("HISTORY", "HISTÓRICO"),
    ("See all ({n})", "Ver todas ({n})"),
    ("Your next matches will be listed here.", "As suas próximas partidas aparecem aqui."),
    ("Match history", "Histórico de partidas"),
    ("Your last 10 matches. They stay here even after you close the game.", "As suas últimas 10 partidas. Elas continuam aqui mesmo depois de fechar o jogo."),

    // Raid Monitor: status
    ("Waiting\u{2026}", "Aguardando\u{2026}"),
    ("Choose your Tarkov Logs folder above to start.", "Para começar, escolha acima a pasta de logs do Tarkov."),
    ("INVALID FOLDER", "PASTA INVÁLIDA"),
    ("This path is not a folder.", "Este caminho não é uma pasta."),
    ("MONITORING", "MONITORANDO"),
    ("No session folder yet. Start the game.", "Nenhum log encontrado nesta pasta. Abra o jogo."),
    ("No application log yet in this session.", "O jogo ainda não gravou o log desta sessão."),
    ("No raid detected yet.", "Nenhuma raid encontrada até agora."),
    ("GAME CLOSED", "JOGO FECHADO"),
    ("Escape from Tarkov is not running.", "O Escape from Tarkov não está aberto."),
    ("IN MENU", "NO MENU"),
    ("Not in a raid. Waiting for the next one.", "Aguardando você entrar em uma raid."),
    ("IN RAID", "EM RAID"),
    ("The comparison is made when you enter as SCAV.", "A comparação é feita quando você entra de SCAV."),
    ("SAME RAID", "É A MESMA RAID"),
    ("DIFFERENT RAID", "É OUTRA RAID"),
    ("Your SCAV joined the raid your PMC was in.", "O seu SCAV entrou na raid em que o seu PMC estava."),
    ("Your SCAV joined a different raid from your PMC.", "O seu SCAV não entrou na raid em que o seu PMC estava."),
    ("Your last SCAV joined the raid your PMC was in.", "O seu último SCAV entrou na raid em que o seu PMC estava."),
    ("Your last SCAV joined a different raid from your PMC.", "O seu último SCAV não entrou na raid em que o seu PMC estava."),

    // Discord
    ("Discord alerts", "Alertas no Discord"),
    ("Send me a private message for every raid", "Receber uma mensagem privada a cada raid"),
    ("It has the map, the server, if you are PMC or SCAV, and the result of the comparison.", "A mensagem traz o mapa, o servidor, se você está de PMC ou SCAV e o resultado da comparação."),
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
    ("The display or its driver refused the change.", "O monitor ou o driver de vídeo recusou o ajuste."),
    ("At Windows limit", "No limite do Windows"),
    ("Windows blocks curves this strong, so the closest allowed one is on screen.", "O Windows não permite um ajuste tão forte. O app aplicou o mais próximo possível."),
    ("Normal colors", "Cores normais"),
    ("The monitor is not being changed.", "O monitor está com as cores originais."),
    ("Applied", "Aplicado"),
    ("These colors are on screen now.", "O monitor está usando estas cores."),
    ("PRESETS", "PRESETS"),
    ("click to apply", "clique para aplicar"),
    ("New preset", "Novo preset"),
    ("New preset {n}", "Novo preset {n}"),
    ("Creates a preset from the colors on screen", "Cria um preset com o ajuste atual"),
    ("Import", "Importar"),
    ("Loads the presets of Gapa / Gamma Panel (gapa.ini)", "Importa os presets do Gapa / Gamma Panel (gapa.ini)"),
    ("Save changes", "Salvar alterações"),
    ("Undo", "Desfazer"),
    ("All saved", "Tudo salvo"),
    ("Reset colors", "Restaurar cores"),
    ("Back to the monitor's normal colors", "Volta às cores originais do monitor"),
    ("Keep", "Cancelar"),
    ("Delete", "Excluir"),
    ("Rename", "Renomear"),
    ("Hotkey", "Atalho"),
    ("Press a key\u{2026}", "Aperte uma tecla\u{2026}"),
    ("Click to set", "Clique para definir"),
    ("Click, then press the key. Esc cancels.", "Clique e aperte a tecla. Esc cancela."),
    ("Clear", "Limpar"),
    ("shared key", "tecla em uso"),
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
    ("Gapa is open and fights for the same hotkeys. Close it to use Raid Vision.", "O Gapa está aberto e usa os mesmos atalhos. Feche o Gapa para usar o Raid Vision."),
    ("Could not read your profiles: {error}", "Não foi possível ler os seus presets: {error}"),
    ("Could not save your profiles: {error}", "Não foi possível salvar os seus presets: {error}"),
    ("There is already a preset called \"{name}\".", "Já existe um preset chamado \"{name}\"."),
    ("{key} was moved here from \"{name}\".", "O atalho {key} era do preset \"{name}\" e agora é deste."),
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
