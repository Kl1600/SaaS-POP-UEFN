import type { Dict } from './fr'
const cs: Dict = {
  meta: { title: 'POP Forge · Pracovní prostor tvůrců v UEFN' },
  nav: { features: 'Funkce', pricing: 'Ceník', faq: 'Otázky', login: 'Přihlásit se', join: 'Do bety', home: 'POP, domů', lang: 'Jazyk', search: 'Hledat zemi' },
  v: {"ia": "AI", "news": "Novinky", "h1a": "Nástroj pro", "h1b": "tvůrce v UEFN.", "sub": "Naplánuj mapu, nech svou AI postavit ji v UEFN a rozděl si výdělky. Od prvního lístečku po vydání, všechno v POP Forge.", "req": "Windows 10 a 11 · propojeno s UEFN · 7 dní Pro zdarma", "winB": "Méně oklik, víc map.", "winS": "Jedna aplikace na celou práci na ostrově.", "shot": "Obrazovka Úkoly v POP Forge", "iaB": "Tvoje AI v UEFN.", "iaS": "Ona vezme úkol, ty máš vše pod kontrolou.", "steps": [{"t": "Otevři POP Forge → Agenti", "d": "Vyber AI a její roli. POP Forge jí dá klíč."}, {"t": "Nasaď ji na úkol", "d": "Přečte pravidla studia, napíše Verse, zkompiluje a zapíše, co udělala."}, {"t": "Schval nebo vrať", "d": "Každá akce se zaznamená. Smazání čeká na tvůj souhlas."}], "working": "pracuje", "ask": "Vezmi další úkol z mapy.", "done": "#42 je hotový: +1 bod za eliminaci, zobrazený nahoře na obrazovce. #43 je odblokovaný.", "ok": "Schválit", "undo": "Vrátit akci", "featB": "Všechno pro tvou mapu.", "featS": "Od prvního lístečku po den vydání.", "tabs": [{"label": "Úkoly", "t": "Hodinové úkoly.", "d": "Mapa rozdělená na malé úkoly, s tím, co co blokuje. Každá změna se zaznamená.", "pts": ["Kanban a závislosti", "Filtr podle člena a štítku", "Tvoje AI bere volné úkoly"]}, {"label": "Plánovat", "t": "Plán, který drží.", "d": "Cíle, úkoly a data Fortnite v jednom kalendáři. Přetáhni úkol na den.", "pts": ["Data Fortnite jako cíl", "Zpoždění odhalená sama", "Týden, měsíc, rok"]}, {"label": "Tabule", "t": "Kreslete mapu spolu.", "d": "Lístečky, tvary, šipky. Hlasujte o nápadech a ty nejlepší proměňte v úkoly.", "pts": ["Živě s týmem", "Hlasování o nápadech", "Lístečky na úkoly nebo stránky"]}, {"label": "Odměny", "t": "Každý ví, kolik dostane.", "d": "Nahraj, co vyplatil Epic: POP spočítá podíl každého. Žádné převody, jen výpočet.", "pts": ["Procentem, pevně nebo za úkol", "Měsíční import nebo CSV", "Výpis pro každého"]}], "strip": [["Rychle.", "Hodinové úkoly, jedno kliknutí dál."], ["Vratně.", "Každou akci v UEFN jde vrátit."], ["Bezpečně.", "Nic na souborech zamčených v Lore."], ["Svobodně.", "Žádná externí AI není nutná."]], "priceB": "Vyber si plán.", "priceS": "7 dní Pro zdarma, bez karty.", "pts": [["Tvoje AI staví v UEFN", "Úkoly, plán, stránky, tabule", "Neomezeně map a členů", "Dělení výdělků a výměna playtestů"], ["Vše ze Starter", "Nápady na mapy a analýza trhu", "Sledování Discover a video trendy"]], "compare": "Podrobné srovnání plánů", "newsB": "POP se každý den posouvá.", "newsS": "Nejnovější změny.", "faqB": "Časté otázky.", "finalB": "Zkrať si to.", "finalS": "Tvoje další mapa začíná v POP Forge.", "finalReq": "Windows 10 a 11 · propojeno s UEFN"},
  pricing: {
    eyebrow: 'Ceník', h2: 'Vyberte si tarif.', p: "POP je v uzavřené betě: přístup přes pořadník. Po spuštění začíná každý účet 7denní zkušební verzí Pro zdarma, bez karty.",
    perMonth: '/ měsíc', compare: 'Porovnat tarify', unlimited: 'Neomezeně', soon: 'Brzy',
    plans: [
      { name: 'Starter', tag: "Pro tvorbu", desc: "Celý pracovní prostor pro tvorbu map, sám nebo v týmu.", cta: 'Zapsat se' },
      { name: 'Pro', tag: "Nejúplnější", desc: "Vše ze Starteru a navíc analýza: nápady na mapy, trh, sledování Discover.", cta: 'Zapsat se' },
    ],
    rows: ['Organizace', 'Hodinové úkoly, Kanban, závislosti', 'Vestavěný asistent (shrnutí dne, zpoždění)', 'Stránky, tabule, plánování a milníky', 'Mapy', 'Členové', 'UEFN', 'POP Forge: synchronizované projekty', 'Organizér aktérů a hromadné úpravy', 'Připojené AI (Claude, Cursor, Codex…)', 'POP Forge: asistované stavění v UEFN', 'Růst', "Nápady na mapy, analýza trhu, sledování Discover", 'Video trendy TikTok a YouTube Shorts', 'Výměna playtestů a den vydání', 'Dělení výdělků a výpisy', 'Discord, GitHub, Lore'],
    perDay: ["Méně než 0,50 € denně", "Méně než 1 € denně"],
    hints: ["", "Mapa rozdělená na hodinové úkoly, včetně toho, co co blokuje", "Každé ráno: co má zpoždění a čím začít", "Dokumentace mapy, nápady naživo a kalendář", "Tolik map, kolik chcete", "Pozvěte celý tým bez příplatku", "", "Vaše AI vidí skutečný projekt UEFN: aktéry a Verse", "", "Připojte svou AI přes MCP; každou akci lze vrátit", "Stavění v UEFN podle jednoduchého zadání", "", "Žánry, které lákají hráče, a kde je ještě místo", "Co právě roste na TikToku a YouTube Shorts", "Najděte testery a připravte den vydání", "Kdo dostane kolik, s výpisem pro každého", "Oznámení a odkazy na vaše nástroje"],
  },
  faq: {
    eyebrow: 'Otázky', h2: 'Na co se nás ptáte.',
    items: [
      ['Potřebuji PC s Windows?', 'Ano: POP Forge běží na PC s Windows, stejně jako UEFN. Web slouží k účtu, předplatnému a jeho zrušení, stažení POP Forge a dokumentaci.'],
      ['Publikuje POP moji mapu?', 'Ne. POP vše připraví (kontrola před publikací, playtesty, plán dne vydání), ale publikace vždy probíhá na portálu tvůrců Epicu.'],
      ['Funguje POP, i když tvořím sám?', "Ano. POP slouží sólo tvůrcům i týmům už od plánu Starter: členy můžete pozvat později, aniž byste cokoli měnili."],
      ['Jaké AI můžu připojit?', 'Ty, které podporují servery MCP: Claude Code, Claude Desktop, Cursor, Codex, Windsurf, VS Code (GitHub Copilot), Gemini CLI. Claude Desktop vyžaduje, aby byl POP online přes HTTPS. Předplatné vaší AI není součástí POP. Chatovací AI v prohlížeči (ChatGPT, Gemini, Copilot na webu) zatím podporované nejsou. Po připojení v „Připojené AI“ vaše AI čte a upravuje úkoly a aktéry v UEFN, píše Verse a každá akce je zaznamenaná a vratná.'],
      ['Odkud jsou čísla v analýze?', 'Z oficiálního Fortnite API od Epicu: hráči, špička současných hráčů, herní čas a retence každé veřejné mapy za 7 dní.'],
      ['Jak získám přístup?', 'POP je v uzavřené betě. Zapište se na čekací listinu: žádosti procházíme jednu po druhé a pak vám pošleme uživatelské jméno a dočasné heslo, které při prvním přihlášení změníte.'],
      ['Kolik to stojí?', 'Ceny jsou uvedeny výše. Platí od otevření POP; členové bety budou upozorněni před jakoukoli platbou.'],
    ],
  },
  foot: { legalTitle: 'Právní informace', made: 'Vytvořeno tvůrci Fortnite pro tvůrce Fortnite.', legal: 'Fortnite a UEFN jsou ochranné známky společnosti Epic Games. POP není s Epic Games spojen ani jí schválen.', product: 'Produkt', help: 'Nápověda', account: 'Účet' },
  wl: {
    eyebrow: 'Uzavřená beta', title: 'Zapsat se na čekací listinu', intro: 'POP otevíráme postupně, abychom se mohli věnovat každému tvůrci. Řekněte nám, kdo jste, a přístup vám pošleme co nejdřív.',
    pageIntro: 'Během bety zakládá účty POP náš tým. Řekněte nám, kdo jste: po schválení dostanete uživatelské jméno a dočasné heslo.',
    invalid: 'Tento přístupový odkaz je neplatný, už použitý nebo vypršel. Požádejte znovu, nebo napište týmu POP.',
    name: 'Jméno nebo přezdívka', email: 'E-mail', studio: 'Studio', optional: '(nepovinné)', studioPh: 'Název studia', team: 'Velikost týmu',
    teams: ['Sám', '2–3', '4–10', 'Víc než 10'], exp: 'Zkušenosti', exps: ['Nováček v UEFN', 'Pár vydaných map', 'Zkušený tvůrce', 'Profesionální studio'],
    links: 'Vaše mapy nebo sítě', linksPh: 'Kódy ostrovů, TikTok, YouTube…', msg: 'Co chcete s POP dělat', msgPh: 'Např. jsme 4 na tycoon mapě a ztrácíme se mezi Discordem a Google Docs.',
    send: 'Požádat o přístup', sending: 'Odesílání…', nospam: 'Žádný spam: píšeme jen kvůli přístupu.', privacy: 'Zásady ochrany soukromí',
    okTitle: 'Zapsáno, díky!', okText: 'Jakmile bude váš přístup připraven, obdržíte e-mail na zadanou adresu s odkazem pro aktivaci účtu. Zkontrolujte i složku se spamem.',
    alreadyTitle: 'Už jste na seznamu.', approvedTitle: 'Váš přístup je už schválený.', approvedText: 'Váš účet je připraven: obdrželi jste e-mail s odkazem pro jeho aktivaci a volbu hesla. Zkontrolujte i složku se spamem.', close: 'Zavřít',
  },
}
export default cs
