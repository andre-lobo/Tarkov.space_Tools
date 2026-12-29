# Tarkov.space Tools

App de Windows em Rust (egui/eframe 0.29), um `.exe` único sem instalador. A pasta local se
chama `SearchRaid` por motivo histórico; o repositório é `andre-lobo/Tarkov.space_Tools`
(público: nada de dado pessoal, IP real, nick ou ID do Discord em código, teste ou foto).

O dia a dia deste projeto é feito a partir da sessão do Tarkov.space, onde ficam as regras
gerais, os textos do site e o comando de publicar.

## Regras

- **Nunca tocar no jogo.** Só ler os arquivos de log e mudar a curva de cores do monitor.
  Nada de injetar, ler memória ou abrir o processo do jogo além de saber se ele está aberto.
- Texto de tela em inglês e português, sempre por `tr("...")`, sem travessão (`–` ou `—`).
  Mensagem do Discord sai **só em inglês**, sem emoji, com os rótulos em negrito.
- Nunca traduzir raid, PMC, SCAV, preset, nem nome de mapa ou de modo.
- "Mesma raid" sozinho não diz nada a quem não conhece o app. Escreva o que aconteceu:
  "O seu SCAV entrou na raid em que o seu PMC estava."
- "Same raid" só é avaliado de PMC para SCAV. O contrário não interessa.
- O `.exe` usa CRT estática (`.cargo/config.toml`) para rodar sem instalar nada.
- A janela tem tamanho fixo (660 x 760) e as telas cabem sem rolagem.
- As configurações continuam em `%APPDATA%\Raid IP Monitor\`. Mudar isso apaga os presets
  de quem já usa.

## Onde fica cada coisa

| Arquivo | O quê |
| --- | --- |
| `src/main.rs` | Janela, bandeja, leitura dos logs (`evaluate`), Discord, configurações |
| `src/monitor.rs` | Tela Raid Monitor, histórico e alertas do Discord |
| `src/vision/mod.rs` | Tela Raid Vision |
| `src/vision/engine.rs` | Presets, atalhos e o que está aplicado na tela |
| `src/vision/gamma.rs` | A conta da curva e as chamadas ao Windows |
| `src/vision/keys.rs` | Nomes das teclas e qual preset uma tecla aciona |
| `src/vision/profiles.rs` | Arquivo de presets, no formato do `gapa.ini` |
| `src/theme.rs` | Cores, fontes, botões, cartões, janelas internas |
| `src/lang.rs` | Traduções |
| `src/update.rs` | Verificação de versão |
| `src/shots.rs` | Fotos do app com dados de exemplo (só com `--features shots`) |

## Como funciona a detecção

- `application_000.log` traz `TRACE-NetworkGameCreate`: perfil, mapa, modo.
- `network-connection_000.log` traz o servidor real (IP e porta). É ele que vale para comparar.
- As duas fontes são casadas pelo horário. O jogo cria uma pasta nova a cada vez que abre.
- PMC é o perfil selecionado no login. Qualquer outro perfil é SCAV.
- O som toca só quando a raid acabou de ser encontrada, nunca ao abrir o app.

## Como fazer

**Texto novo na tela:** escreva `tr("Text in English")` e acrescente o par em `PT`, em
`src/lang.rs`. O teste acusa texto sem tradução e tradução que ninguém usa. Texto guardado
para desenhar depois é marcado com `msg("...")`.

**Mudar o visual:** use as cores e peças de `theme.rs`. Depois tire as fotos e olhe as duas
línguas, porque o português é mais longo:

```powershell
pwsh D:\Projetos\TarkovBook\scripts\dev\fotos-tools.ps1 -Pasta C:\fotos
```

O script compila com `--features shots` e abre o app em uma área de trabalho invisível.

Esse modo não lê logs, não registra atalho e não muda as cores do monitor.

**Testar:** `cargo test`. Antes de abrir o app de verdade, lembre que ele registra atalhos
globais e muda as cores da tela de quem está usando o computador.

**Publicar:** suba `version` no `Cargo.toml`, faça commit e push, e rode na pasta do
Tarkov.space:

```bash
npm run publicar tools "What changed, in English"
```

O app descobre a versão nova pelo `versions.json` do repositório de downloads. O GitHub
Actions daqui só testa e compila; ele não publica mais nada.
