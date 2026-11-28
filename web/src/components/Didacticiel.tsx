// Didacticiel au premier passage sur un onglet (#496) : 3 ou 4 bulles qui pointent l'essentiel de la page.
// Vu une fois par onglet et par compte : la liste des onglets vus est gardée dans ui_prefs.tours (#493).
import { useEffect, useLayoutEffect, useRef, useState } from 'react'
import { X } from '../icons'
import { LeoVisage } from './LeoVisage'
import { norm } from '../leoActions'
import { api } from '../api'
import { useApp } from '../state'
import { uiScale } from '../zoom'
import { tr } from '../i18n/t'

type Etape = { sel?: string; txt?: string; titre: string; texte: string }

/** Étapes par onglet. `sel` vise une zone de la page (dans <main>, sauf si elle commence par « @ ») ; absente ou
 * introuvable, la bulle se centre. */
const ETAPES = (): Record<string, Etape[]> => ({
  dashboard: [
    { sel: '.phead', titre: tr("L’en-tête"), texte: tr("Le nom de la map et le raccourci vers ses tâches.") },
    { sel: 'section.tiles', titre: tr("Les chiffres clés"), texte: tr("Tâches en cours, bloquées et finies cette semaine, prochain objectif, gains du dernier mois et joueurs du dernier playtest.") },
    { sel: 'section.card', txt: tr("Avis de faisabilité"), titre: tr("Avis de faisabilité"), texte: tr("Donnez une date de sortie visée : POP dit si elle tient avec l’équipe et les heures de chacun.") },
    { sel: 'section.card', txt: tr("À faire aujourd'hui"), titre: tr("À faire aujourd’hui"), texte: tr("Vos tâches d’une heure prévues aujourd’hui et demain : cochez-les ou commencez-les d’ici.") },
    { sel: 'section.card', txt: tr("Prochains objectifs"), titre: tr("Prochains objectifs"), texte: tr("Les jalons de la map, recalculés quand une tâche prend du retard.") },
    { sel: 'section.card', txt: tr("Fil d'avancement"), titre: tr("Fil d’avancement"), texte: tr("Ce que l’équipe et les IA ont fait, au fil du temps.") },
    { sel: 'section.card', txt: tr("Journal d'activités"), titre: tr("Journal d’activités"), texte: tr("Chaque action sur la map, avec qui l’a faite : rien ne se perd.") },
    { sel: '@.side nav, @.side .nav', titre: tr("La barre latérale"), texte: tr("Tous les onglets de la map. Repliez une catégorie au clic sur son titre ; déplacez un onglet avec sa poignée ⋮⋮.") },
    { sel: '@.top', titre: tr("La barre du haut"), texte: tr("Où vous êtes, l’état de POP Forge et de votre IA, la recherche (Ctrl K), les notifications, le thème et le bouton + pour créer.") },
    { sel: '@.popy-fab', titre: tr("Léo, l’assistant"), texte: tr("Demandez-lui « crée une tâche pour demain », « liste les tâches en retard »… Il vous montre ce qu’il va faire avant de le faire.") },
  ],
  planifier: [
    { sel: '.pcal-main', titre: tr("Le calendrier"), texte: tr("Objectifs, tâches et dates Fortnite sur un même calendrier. Cliquez un jour pour ajouter un événement, glissez une tâche pour la replanifier.") },
    { sel: '.pcal-side', titre: tr("Les calendriers"), texte: tr("Le mois en miniature et ce que vous voulez voir : objectifs, tâches, dates Fortnite…") },
    { sel: '.phead .btn', txt: tr("Équipe et faisabilité"), titre: tr("Équipe et faisabilité"), texte: tr("Qui travaille sur la map, combien d’heures par semaine, et si la date de sortie tient.") },
  ],
  taches: [
    { sel: '.tabs', titre: tr("Kanban ou dépendances"), texte: tr("Le Kanban pour avancer, le graphe des dépendances pour voir ce qui bloque quoi.") },
    { sel: 'section.col', txt: tr("À faire"), titre: tr("À faire"), texte: tr("Les tâches d’une heure qui attendent. Une tâche ne peut commencer que quand celles dont elle dépend sont finies.") },
    { sel: 'section.col', txt: tr("En cours"), titre: tr("En cours"), texte: tr("Ce sur quoi l’équipe travaille. Glissez une carte d’une colonne à l’autre pour changer son statut.") },
    { sel: 'section.col', txt: tr("Bloqué"), titre: tr("Bloqué"), texte: tr("Ce qui coince : ouvrez la tâche pour dire pourquoi, l’équipe est prévenue.") },
    { sel: 'section.col', txt: tr("Fait"), titre: tr("Fait"), texte: tr("Les tâches terminées ; les tâches UEFN demandent un archivage Lore pour être fermées.") },
    { sel: '@.plusbtn', titre: tr("Créer une tâche"), texte: tr("Le bouton + crée une tâche, une page ou un tableau en un clic. Léo peut aussi le faire pour vous.") },
  ],
  pages: [
    { sel: '.phead .btn', txt: tr("Nouvelle page"), titre: tr("Nouvelle page"), texte: tr("Les docs de la map : règles, design, idées. Vous et vos IA les lisez et les modifiez.") },
    { sel: '.phead .btn', txt: tr("Modèles UEFN"), titre: tr("Modèles UEFN"), texte: tr("Partez d’un modèle prêt : document de design, règles, liste d’appareils…") },
    { sel: '.phead .btn', txt: tr("Importer"), titre: tr("Importer"), texte: tr("Importez un document existant (Markdown) pour le retrouver ici.") },
    { sel: 'nav.tree', titre: tr("L’arborescence"), texte: tr("Rangez les pages en dossiers, mettez en favori celles que vous ouvrez souvent ; la corbeille garde les pages supprimées.") },
    { sel: '.doc > .card:not(.tree)', titre: tr("L’éditeur"), texte: tr("Tapez « / » pour insérer un bloc, « # » pour un titre, @Prénom pour mentionner quelqu’un.") },
  ],
  tableau: [
    { sel: '.phead', titre: tr("Vos tableaux"), texte: tr("Choisissez un tableau ou créez-en un nouveau, vide ou à partir d’un modèle.") },
    { sel: '.wbtop .toolbar', titre: tr("Les outils"), texte: tr("Sélection, post-it, texte, formes, flèches, stylo et gomme. Chaque outil a sa touche (N pour un post-it…).") },
    { sel: '.wbtop .toolbar:last-child', titre: tr("Présenter et exporter"), texte: tr("Présentez le tableau cadre par cadre, exportez-le en PNG, SVG ou PDF, ou passez en plein écran.") },
    { sel: '.wbbody', titre: tr("Le tableau"), texte: tr("Posez les idées à plusieurs, en direct. Votez pour les meilleurs post-it, puis transformez-les en tâches.") },
  ],
  lancer: [
    { sel: '.tabs', titre: tr("Les étapes de la sortie"), texte: tr("Discover, Vérification, Test et Jour J : passez d’un onglet à l’autre au fil de la sortie.") },
    { sel: 'section.card', txt: tr("Prêt pour Discover"), titre: tr("Prêt pour Discover"), texte: tr("Une note sur 100 et ce qui manque pour avoir une chance dans les rangées de Discover.") },
    { sel: 'section.card', txt: tr("Suivi dans Discover"), titre: tr("Suivi dans Discover"), texte: tr("Où apparaît la map dans Discover une fois publiée.") },
    { sel: 'section.card', txt: tr("Chiffres privés"), titre: tr("Chiffres privés du Creator Portal"), texte: tr("Joueurs, rétention et temps de jeu, importés depuis votre Creator Portal.") },
    { sel: 'section.card', txt: tr("Mises à jour"), titre: tr("Mises à jour"), texte: tr("Préparez et suivez les mises à jour de la map après sa sortie.") },
    { sel: 'section.card', txt: tr("Miniature"), titre: tr("Miniature"), texte: tr("La vignette de la map : préparez-la et vérifiez qu’elle respecte les règles d’Epic.") },
  ],
  remunerer: [
    { sel: 'section.tiles', titre: tr("Le mois en cours"), texte: tr("Ce qu’Epic a versé, les montants fixes et à la tâche, et la part en pourcentage.") },
    { sel: 'section.card', txt: tr("Règles de partage"), titre: tr("Règles de partage"), texte: tr("Pourcentage, montant fixe ou paiement à la tâche : fixez qui touche quoi.") },
    { sel: 'section.card', txt: tr("Import mensuel"), titre: tr("Import mensuel"), texte: tr("Saisissez ou importez (CSV) ce qu’Epic vous a versé ce mois-ci.") },
    { sel: 'section.card', txt: tr("Relevé par personne"), titre: tr("Relevé par personne"), texte: tr("La part de chacun, prête à envoyer. POP calcule, il ne transfère jamais d’argent.") },
  ],
  // Écrans de POP Forge (#522), même style.
  'forge-accueil': [
    { sel: '.forge-h1', titre: tr("Bienvenue dans POP Forge"), texte: tr("Vos maps et leur projet UEFN : reliez une map à son projet pour que POP et vos IA pilotent UEFN.") },
    { sel: '@.forge .side nav[aria-label="Forge"]', titre: tr("Les écrans de Forge"), texte: tr("Agents, Plan 2D, Outils, Vérifications, Bibliothèque. Repliez une catégorie au clic sur son titre ; réordonnez en tenant les points ⋮⋮.") },
    { sel: '@.forge .top .badge', titre: tr("L’état du relais"), texte: tr("Vert : UEFN est relié et POP peut agir. Rouge : ouvrez UEFN et son serveur MCP, puis reliez le projet.") },
  ],
  'forge-agents': [
    { sel: '.term-haut', titre: tr("Vos agents"), texte: tr("Chaque terminal est une de vos IA connectées qui travaille sur la map : tâches, UEFN, Verse.") },
    { sel: '.term-haut button', titre: tr("+ Terminal"), texte: tr("Ouvrez le terminal d’une IA connectée. Claude répond tout de suite quand il tourne sur ce PC.") },
    { sel: '.term-grille', titre: tr("Les terminaux"), texte: tr("Écrivez à un agent en bas de son terminal ; ouvrez-le dans une fenêtre à part si vous voulez.") },
  ],
  'forge-terminal': [
    { sel: '@.term-corps', titre: tr("Le terminal de l’agent"), texte: tr("Ce que l’agent fait et vous répond, en direct.") },
    { sel: '@.term-invite', titre: tr("Lui écrire"), texte: tr("Tapez votre demande et Entrée. Ctrl+Espace pour dicter.") },
  ],
  'forge-verifier': [
    { sel: '.forge-h1, .forge-contenu > .stack > .stack > .card', titre: tr("Les vérifications"), texte: tr("POP contrôle le niveau UEFN : ce qui bloque la publication et ce qu’il vaut mieux corriger.") },
    { sel: '.verif-bloq, .verif-erreurs, .forge-contenu > .stack > .stack', titre: tr("Ce qui bloque"), texte: tr("Cliquez un problème pour le voir dans UEFN ou le confier à un agent.") },
    { sel: '.card.stack', titre: tr("Les scénarios de test"), texte: tr("Des parcours de joueur que vos agents rejouent pour vérifier la map.") },
  ],
  'forge-plan': [
    { sel: '.p2', titre: tr("Le plan 2D"), texte: tr("Le niveau UEFN vu de dessus : acteurs, zones et mesures.") },
    { sel: '.p2-apercu, .p2 canvas, .p2 svg', titre: tr("Choisir un acteur"), texte: tr("Cliquez un acteur pour voir son nom et ses réglages ; molette pour zoomer.") },
  ],
  'forge-bibliotheque': [
    { sel: '.forge-h1, .forge-contenu > .stack', titre: tr("La bibliothèque"), texte: tr("Ce que le studio réutilise : modules Verse, assets 3D, images et sons.") },
    { sel: '.tabs', titre: tr("Public ou à vous"), texte: tr("Les créations publiques de la communauté, et les vôtres.") },
  ],
  'forge-outils': [
    { sel: '.outils-grille', titre: tr("Les outils"), texte: tr("Miniature, Texte 3D, Texte 2D, Low Mesh : des outils qui préparent les assets de la map sur votre PC.") },
    { sel: '.outil-carte', titre: tr("Ouvrir un outil"), texte: tr("Cliquez une carte. Rien n’est importé dans UEFN sans votre accord, et chaque import s’annule depuis le journal.") },
  ],
  analyse: [
    { sel: '.afaire-start, .phead', titre: tr("Trouver les maps à faire"), texte: tr("POP cherche les genres qui attirent les joueurs et où il reste de la place, et vous propose des idées de maps.") },
    { sel: '.afaire-srcs', titre: tr("Les sources"), texte: tr("Connectez YouTube, TikTok, X ou Reddit pour voir aussi ce qui buzze en vidéo. Facultatif.") },
  ],
})

/** Fenêtre « Bienvenue dans … » avant la visite (#573) : nom de l'onglet et une phrase. */
const ACCUEIL = (): Record<string, [string, string]> => ({
  dashboard: [tr("Dashboard"), tr("Le tableau de bord de la map : où elle en est, ce qui bloque et quoi faire aujourd’hui.")],
  planifier: [tr("Planifier"), tr("Le calendrier de la map : objectifs, tâches et dates Fortnite, et si la sortie tient.")],
  taches: [tr("Tâches"), tr("La map découpée en tâches d’une heure, avec ce qui bloque quoi.")],
  pages: [tr("Pages"), tr("La documentation de la map, que vous et vos IA lisez et modifiez.")],
  tableau: [tr("Tableau blanc"), tr("L’espace pour poser les idées à plusieurs, en direct, puis en faire des tâches.")],
  lancer: [tr("Lancer et suivre"), tr("Tout pour sortir la map : Discover, vérification, playtests et jour J.")],
  remunerer: [tr("Rémunérer"), tr("Ce qu’Epic vous verse et la part de chacun, calculée par POP.")],
  analyse: [tr("Maps à faire"), tr("Les genres qui attirent des joueurs et où il reste de la place.")],
})

function cible(sel?: string, txt?: string): HTMLElement | null {
  if (!sel) return null
  for (const s of sel.split(',').map(x => x.trim())) {
    const tous = s.startsWith('@') ? [...document.querySelectorAll(s.slice(1))] : [...document.querySelectorAll(`main ${s}`), ...document.querySelectorAll(s)]
    const vu = norm(txt ?? '')
    const el = tous.find(e => e instanceof HTMLElement && e.getClientRects().length > 0 && (!txt || norm((e as HTMLElement).innerText).startsWith(vu) || norm((e.querySelector('h1,h2,h3,b,strong') as HTMLElement | null)?.innerText ?? '').startsWith(vu)))
    if (el instanceof HTMLElement) return el
  }
  return null
}

// Échelle réelle de l'interface (html { zoom }), mesurée comme dans zoom.ts : selon le navigateur, les mesures
// sont déjà en pixels CSS ou non (#542 : la zone était décalée dans la fenêtre Forge, zoomée à 90 %).
const zoom = uiScale
const MARGE = 8

/** Contour d'un rectangle arrondi pour le voile (règle evenodd : la zone reste nette). */
function trou(W: number, H: number, r: DOMRect | null) {
  const cadre = `M0 0H${W}V${H}H0Z`
  if (!r) return `path(evenodd, '${cadre}')`
  const x = r.left - MARGE, y = r.top - MARGE, w = r.width + 2 * MARGE, h = r.height + 2 * MARGE, k = Math.min(14, w / 2, h / 2)
  return `path(evenodd, '${cadre} M${x + k} ${y}H${x + w - k}A${k} ${k} 0 0 1 ${x + w} ${y + k}V${y + h - k}A${k} ${k} 0 0 1 ${x + w - k} ${y + h}H${x + k}A${k} ${k} 0 0 1 ${x} ${y + h - k}V${y + k}A${k} ${k} 0 0 1 ${x + k} ${y}Z')`
}

/** Touches qui font défiler la page : bloquées pendant le didacticiel. */
const TOUCHES = new Set([' ', 'PageUp', 'PageDown', 'Home', 'End', 'ArrowUp', 'ArrowDown'])

/** Affiche le didacticiel de l'onglet `page` s'il n'a pas encore été vu par ce compte. */
export function Didacticiel({ page }: { page: string }) {
  const { me } = useApp()
  const toutes = ETAPES()[page]
  const accueil = ACCUEIL()[page]
  const debut = accueil ? -1 : 0
  // Étapes dont la zone existe vraiment sur la page (une carte cachée est sautée), fixées au début de la visite.
  const [liste, setListe] = useState<Etape[] | null>(null)
  const etapes = liste ?? toutes
  const vus: string[] = me?.ui_prefs?.tours ?? []
  const [i, setI] = useState(debut)
  const [pret, setPret] = useState(false)
  const [fini, setFini] = useState<string[]>([])
  const [r, setR] = useState<DOMRect | null>(null)
  const [, setTaille] = useState(0)
  const actif = !!me && !!toutes && !vus.includes(page) && !fini.includes(page)
  const fin = () => {
    setFini(f => [...f, page])
    const all = { ...(me!.ui_prefs ?? {}), tours: [...vus, page] }
    me!.ui_prefs = all
    api.put('/api/me/ui-prefs', all).catch(() => {})
  }
  // On attend que la page ait dessiné ses zones avant la première bulle.
  useEffect(() => {
    setI(debut); setPret(false); setListe(null)
    if (!actif) return
    const t = setTimeout(() => { setListe(toutes.filter(e => !e.sel || cible(e.sel, e.txt))); setPret(true) }, 900)
    return () => clearTimeout(t)
  }, [page, actif])
  // Pas de défilement à la main pendant le didacticiel (molette, tactile, clavier) ; ← → et Échap le pilotent.
  useEffect(() => {
    if (!actif || !pret) return
    const bloque = (e: Event) => { if (!(e.target as HTMLElement)?.closest?.('.tuto')) e.preventDefault() }
    const touche = (e: KeyboardEvent) => {
      if (TOUCHES.has(e.key) && !(e.target as HTMLElement)?.closest?.('input, textarea, [contenteditable]')) e.preventDefault()
    }
    const o = { passive: false, capture: true } as AddEventListenerOptions
    window.addEventListener('wheel', bloque, o); window.addEventListener('touchmove', bloque, o); window.addEventListener('keydown', touche, o)
    return () => { window.removeEventListener('wheel', bloque, o); window.removeEventListener('touchmove', bloque, o); window.removeEventListener('keydown', touche, o) }
  }, [actif, pret])
  useLayoutEffect(() => {
    if (!actif || !pret) return
    // La page défile toute seule jusqu'à la zone si elle est coupée ou hors de l'écran.
    const el = i < 0 ? null : cible(etapes[i]?.sel, etapes[i]?.txt)
    if (el) {
      const b = el.getBoundingClientRect(), H = window.innerHeight
      if (b.top < 70 || b.bottom > H - 20) el.scrollIntoView({ block: b.height > H * 0.6 ? 'start' : 'center', inline: 'nearest', behavior: 'smooth' })
    }
    // L'interface est zoomée à 90 % sur grand écran (html { zoom }) : on ramène la zone en pixels CSS.
    const maj = () => {
      const b = i < 0 ? undefined : cible(etapes[i]?.sel, etapes[i]?.txt)?.getBoundingClientRect()
      const z = zoom()
      // Zone gardée à l'intérieur de l'écran, avec la même marge que le contour.
      const vw = window.innerWidth / z, vh = window.innerHeight / z, m = MARGE + 4
      if (!b) { setR(null) } else {
        const l = Math.max(m, b.left / z), t = Math.max(m, b.top / z), rr = Math.min(vw - m, b.right / z), bb = Math.min(vh - m, b.bottom / z)
        setR(new DOMRect(l, t, Math.max(0, rr - l), Math.max(0, bb - t)))
      }
      setTaille(window.innerWidth * 10000 + window.innerHeight)
    }
    maj(); const t1 = setTimeout(maj, 300), t2 = setTimeout(maj, 700)
    window.addEventListener('resize', maj); window.addEventListener('scroll', maj, true)
    return () => { clearTimeout(t1); clearTimeout(t2); window.removeEventListener('resize', maj); window.removeEventListener('scroll', maj, true) }
  }, [i, pret, actif, page])
  const avant = () => setI(Math.max(debut, i - 1))
  const apres = () => i + 1 < etapes.length ? setI(i + 1) : fin()
  // ← → et Échap marchent même si le focus a quitté la bulle (clic sur le voile, #542).
  const nav = useRef({ avant, apres, fin })
  nav.current = { avant, apres, fin }
  useEffect(() => {
    if (!actif || !pret) return
    const k = (ev: KeyboardEvent) => {
      if ((ev.target as HTMLElement)?.closest?.('input, textarea, [contenteditable]')) return
      const f = ev.key === 'ArrowRight' ? nav.current.apres : ev.key === 'ArrowLeft' ? nav.current.avant : ev.key === 'Escape' ? nav.current.fin : null
      if (f) { ev.preventDefault(); ev.stopPropagation(); f() }
    }
    window.addEventListener('keydown', k, true)
    return () => window.removeEventListener('keydown', k, true)
  }, [actif, pret])
  if (!actif || !pret || !etapes.length) return null
  if (i < 0 && accueil) return <>
    <div className="tuto-voile" aria-hidden="true" onClick={ev => ev.stopPropagation()} />
    <div className="tuto tuto-accueil" role="dialog" aria-modal="true" aria-label={tr("Bienvenue dans {0}", [accueil[0]])}
      onKeyDown={ev => { if (ev.key === 'Escape') fin(); else if (ev.key === 'ArrowRight') setI(0) }}>
      <button className="iconbtn tuto-x" aria-label={tr("Passer le didacticiel")} onClick={fin}><X size={16} /></button>
      <LeoVisage size={56} />
      <h2>{tr("Bienvenue dans {0}", [accueil[0]])}</h2>
      <p>{accueil[1]}</p>
      <span className="small muted">{tr("Visite en {0} étapes, moins d’une minute.", [String(etapes.length)])}</span>
      <div className="row" style={{ gap: 10, justifyContent: 'center', marginTop: 18 }}>
        <button className="btn" onClick={fin}>{tr("Passer")}</button>
        <button className="btn pri" autoFocus onClick={() => setI(0)}>{tr("Suivant")}</button>
      </div>
    </div>
  </>
  const e = etapes[i]
  // Bulle sous la zone visée, sinon au-dessus, sinon en bas de l'écran ; centrée sans zone.
  const W = 340, HB = 200
  const z = zoom()
  const vw = window.innerWidth / z, vh = window.innerHeight / z
  const style: React.CSSProperties = r
    ? { left: Math.max(12, Math.min(vw - W - 12, r.left + Math.min(r.width, 400) / 2 - W / 2)),
        top: r.bottom + MARGE + 12 + HB < vh ? r.bottom + MARGE + 12 : r.top - MARGE - 12 - HB > 0 ? r.top - MARGE - 12 - HB : vh - HB - 16 }
    : { left: '50%', top: '40%', transform: 'translate(-50%, -50%)' }
  return <>
    <div className="tuto-voile" style={{ clipPath: trou(vw, vh, r) }} aria-hidden="true" onClick={ev => ev.stopPropagation()} />
    {r && <div className="tuto-zone" style={{ left: r.left - MARGE, top: r.top - MARGE, width: r.width + 2 * MARGE, height: r.height + 2 * MARGE }} aria-hidden="true" />}
    <div className="tuto" style={{ ...style, width: W }} role="dialog" aria-modal="true" aria-label={tr("Didacticiel")}>
      <div className="row" style={{ justifyContent: 'space-between', alignItems: 'center' }}>
        <span className="tuto-pas">{etapes.map((_, k) => <i key={k} className={k === i ? 'on' : k < i ? 'vu' : ''} />)}<span className="small muted">{tr("{0} sur {1}", [String(i + 1), String(etapes.length)])}</span></span>
        <button className="iconbtn" aria-label={tr("Passer le didacticiel")} onClick={fin}><X size={16} /></button>
      </div>
      <b>{e.titre}</b>
      <p className="small" style={{ margin: '6px 0 12px' }}>{e.texte}</p>
      <div className="row" style={{ gap: 8, alignItems: 'center' }}>
        <button className="btn ghost" onClick={fin}>{tr("Passer")}</button>
        <span style={{ flex: 1 }} />
        <button className="btn" onClick={avant} disabled={i === 0 && !accueil}>{tr("Précédent")}</button>
        <button className="btn pri" autoFocus onClick={apres}>{i + 1 < etapes.length ? tr("Suivant") : tr("Terminer")}</button>
      </div>
    </div>
  </>
}
