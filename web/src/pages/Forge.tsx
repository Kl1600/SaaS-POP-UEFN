// POP Forge (#78) : interface de l'application de bureau, centrée sur la construction avec l'IA (maquettes validées
// par Kl1600 le 24/11). Servie par POP sur /forge et affichée dans Forge ; elle parle au relais POP Forge de Forge par
// ses commandes (projets, état, liaison). Tout le travail se fait dans Forge (décision du 30/11, #846) : les écrans de
// gestion du site s'y ouvrent sous /forge/… ; seuls le compte et l'abonnement s'ouvrent dans le navigateur.
import { deconnecter } from '../session'
import { BandeauNonEnregistreMap } from '../components/NonEnregistre'
import { useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState } from 'react'
import NOUVEAUTES from '../../../forge/NOUVEAUTES.md?raw'
import { Routes, useLocation, useNavigate } from 'react-router-dom'
import { navSite } from '../components/Layout'
import { CreateHost, openCreate } from '../components/MapSwitcher'
import { siteRoutes } from '../siteRoutes'
import { AlertTriangle, Bell, Lock, Bot, Building2, CalendarDays, FileText, Check, ChevronDown, ChevronsUpDown, ClipboardCheck, ExternalLink, FolderOpen, Grid3x3, GripVertical, Home, Library, Lightbulb, ListChecks, Minus, Moon, Play, Plus, RefreshCw, Rocket, ShieldCheck, Square, Sun, User, Users, Wrench, X } from '../icons'
import LangPicker from '../components/LangPicker'
import { ForgeAgents, type Mission } from '../components/ForgeAgents'
import { ForgeEquipe } from '../components/ForgeEquipe'
import { nomAgent } from '../components/StudioScene'
import { useQuestionsIA } from '../components/QuestionsIA'
import { BoutonRetour } from '../components/Retour'
import { ForgeOutils } from '../components/ForgeMiniature'
import { ForgeDictee, RACCOURCIS, raccourci, choisirRaccourci, type Raccourci } from '../components/ForgeDictee'
import { Selecteur } from '../components/Selecteur'
import { useApp, studioName, useLive, useLoad } from '../state'
import { ago, api } from '../api'
import { tr, tx, txPhrase, txAction } from '../i18n/t'
import { codeEtat, libelleEtat } from '../forgeEtat'
import { ForgeBibliotheque } from '../components/ForgeBibliotheque'
import { ForgeVerse } from '../components/ForgeVerse'
import { ForgeVerifications } from '../components/ForgeVerifications'
import { ForgeAudit } from '../components/ForgeAudit'
import { ForgeScenarios } from '../components/ForgeScenarios'
import { ForgeAssistant } from '../components/ForgeAssistant'
import Plan2D from './Plan2D'
import Pages, { NavPagesCtx } from './Pages'
import { Didacticiel } from '../components/Didacticiel'
import { GuideDrawer } from '../components/Guide'
import { LeoVisage } from '../components/LeoVisage'
import { resolvePath } from '../routes'
import { cssRect } from '../zoom'
import { ConfirmMove, isAdmin, previewMove, type Drag, type Pending } from '../components/MoveMap'

type Invoke = <T = any>(cmd: string, args?: Record<string, unknown>) => Promise<T>
/** Version installée de Forge (#437) ; `null` pour une Forge d'avant 0.3.2 (pas de commande) ou hors Forge. */
function useVersionForge(invoke: Invoke | null): string | null {
  const [v, setV] = useState<string | null>(null)
  useEffect(() => { invoke?.<string>('forge_version').then(setV).catch(() => setV(null)) }, [invoke])
  return v
}

/** Nouveautés de chaque version de Forge (#437), tirées de forge/NOUVEAUTES.md au moment de la construction. */
function nouveautes(): { version: string; date: string; lignes: string[] }[] {
  const res: { version: string; date: string; lignes: string[] }[] = []
  for (const l of NOUVEAUTES.split('\n')) {
    const m = l.match(/^##\s+(\S+)\s*·\s*(.*)$/)
    if (m) res.push({ version: m[1], date: m[2].trim(), lignes: [] })
    else if (res.length && l.trim().startsWith('- ')) res[res.length - 1].lignes.push(l.trim().slice(2))
  }
  return res
}

// Commandes de Forge (#586) : leurs messages d'erreur sont en français (forge/src, link/src) ; ils passent ici par tx()
// pour s'afficher dans la langue de l'interface, quel que soit le composant qui appelle.
let invokeTraduit: Invoke | null = null
const forgeInvoke = (): Invoke | null => {
  const w = window as any
  const brut = w.__TAURI__?.core?.invoke ?? w.__TAURI_INTERNALS__?.invoke
  if (!brut) return null
  invokeTraduit ??= ((cmd: string, args?: Record<string, unknown>) =>
    brut(cmd, args).catch((e: unknown) => { throw typeof e === 'string' ? tx(e) : e })) as Invoke
  return invokeTraduit
}
type Liaison = { projet: string; map: string; serveur: string; liens?: { projet: string; map: string }[]; ignores?: string[] } | null
type Section = 'accueil' | 'agents' | 'equipe' | 'documentation' | 'verifier' | 'plan' | 'bibliotheque' | 'outils' | 'reglages'

const SECTIONS: [Section, string, any][] = [
  ['accueil', tr("Accueil"), Home],
  ['agents', tr("Agents"), Bot],
  ['equipe', tr("Équipe"), Users],
  ['documentation', tr("Documentation"), FileText],
  ['verifier', tr("Vérifications"), ShieldCheck],
  ['plan', tr("Plan 2D"), Grid3x3],
  ['bibliotheque', tr("Bibliothèque"), Library],
  ['outils', tr("Outils"), Wrench],
]
/** Catégories de la barre latérale (#521), comme sur le site : Accueil seul en tête, puis des catégories
 * repliables dont on peut réordonner les onglets. */
const GROUPES: [string, string, Section[]][] = [
  ['', '', ['accueil']],
  ['construire', tr("Construire"), ['agents', 'equipe', 'plan', 'outils']],
  // Documentation : c'est l'onglet « Pages » de la catégorie Créer du site (#846).
  ['projet', tr("Projet"), ['verifier', 'bibliotheque']],
]
type NavForge = { order?: Record<string, string[]>; collapsed?: string[] }
/** Ordre choisi par le compte, puis les onglets absents des préférences (nouveaux) à leur place d'origine. */
function ranger(p: NavForge): [string, string, Section[]][] {
  return GROUPES.map(([k, t, items]) => {
    if (!k) return [k, t, items]
    const choisis = (p.order?.[k] ?? []).filter((x): x is Section => items.includes(x as Section))
    return [k, t, [...choisis, ...items.filter(x => !choisis.includes(x))]]
  })
}
// Écrans encore vides : ce qu'ils feront et les issues qui les rempliront (critère 7 de #78).
const A_VENIR: Partial<Record<Section, [string, string]>> = {
  bibliotheque: [tr("Tout ce que le studio réutilise : modules Verse, 3D, images et sons, installés en un clic."), '#86, #92, #382'],
  outils: [tr("Assets inutilisés, ambiances lumineuses, renommer et supprimer sans risque."), tr("issues à créer après les écrans principaux")],
}

const ROLES: Record<string, string> = { owner: tr("propriétaire"), admin: tr("admin"), member: tr("membre"), viewer: tr("invité") }
const nomDossier = (p: string) => p.split(/[\\/]/).filter(Boolean).pop() ?? p
const memeServeur = (a: string, b: string) => a.replace(/\/+$/, '').toLowerCase() === b.replace(/\/+$/, '').toLowerCase()
/** Ouvre un écran du site dans Forge (#846), sous /forge/… ; hors de Forge, dans la page. */
let naviguer: ((to: string) => void) | null = null
const ouvrirPOP = (chemin: string) => { if (naviguer) naviguer(chemin === '/' ? '/forge' : '/forge' + chemin); else window.location.href = chemin }
/** Compte et abonnement restent sur le site : Forge renvoie ces adresses vers le navigateur (garde de navigation). */
const ouvrirSite = (chemin: string) => { window.location.href = chemin }
/** Adresse du site affichée dans Forge : /forge/map/12/taches → /map/12/taches ; '' pour un écran propre à Forge. */
const cheminSite = (p: string) => p === '/forge' || p === '/forge/' ? '' : p.startsWith('/forge/') ? p.slice(6) : p
const DISCORD = 'https://discord.gg/UVhrZKMUE'
// Dans Forge, Tauri ouvre un site externe dans le navigateur du système et refuse la navigation (#576).
// UEFN lancé par Forge (#812) : il met une minute ou plus à se relier. D'ici là (3 min au plus), les boutons de
// lancement restent désactivés avec « UEFN démarre… », sinon une seconde demande le trouvait « déjà ouvert ».
const DEMARRAGE_MS = 3 * 60_000
let demarrageDepuis = 0
const abonnesDemarrage = new Set<() => void>()
const signalerDemarrage = (t: number) => { demarrageDepuis = t; abonnesDemarrage.forEach(f => f()) }
/** Lance UEFN sur `projet` et marque son démarrage ; rend le message de Forge traduit. */
async function lancerUefn(invoke: Invoke, projet: string): Promise<string> {
  const r = await invoke<string>('ouvrir_uefn', { projet })
  signalerDemarrage(Date.now())
  return tx(r)
}
/** Vrai pendant le démarrage d'UEFN lancé par Forge, jusqu'à sa connexion ou 3 min. */
function useDemarrageUefn(etat: string): boolean {
  const [, maj] = useState(0)
  useEffect(() => { const f = () => maj(n => n + 1); abonnesDemarrage.add(f); return () => { abonnesDemarrage.delete(f) } }, [])
  const connecte = codeEtat(etat) === 'connecte'
  useEffect(() => { if (connecte && demarrageDepuis) signalerDemarrage(0) }, [connecte])
  const reste = demarrageDepuis + DEMARRAGE_MS - Date.now()
  useEffect(() => {
    if (reste <= 0) return
    const t = setTimeout(() => maj(n => n + 1), reste + 50)
    return () => clearTimeout(t)
  }, [demarrageDepuis])
  return !connecte && reste > 0
}
const ouvrirExterne = (url: string) => { if ((window as unknown as { __TAURI__?: unknown }).__TAURI__) window.location.href = url; else window.open(url, '_blank', 'noopener') }

export default function Forge() {
  const app = useApp()
  const navigate = useNavigate()
  const loc = useLocation()
  naviguer = navigate
  // Écran du site ouvert dans Forge (#846) ; une adresse du site sans /forge (lien d'une page) reprend /forge devant.
  const site = cheminSite(loc.pathname)
  useEffect(() => { if (!loc.pathname.startsWith('/forge')) navigate('/forge' + loc.pathname + loc.search, { replace: true }) }, [loc.pathname, loc.search])
  const invoke = forgeInvoke()
  // Lien « Ouvrir dans Forge » du site (#297) : Forge arrive sur /forge?map=…&tache=….
  const [lien] = useState(() => { const q = new URLSearchParams(location.search); return { map: Number(q.get('map')) || null, tache: Number(q.get('tache')) || null, page: Number(q.get('page')) || null } })
  const [section, choisirSection] = useState<Section>(lien.map ? (lien.page ? 'documentation' : 'agents') : 'accueil')
  // Un écran de Forge quitte l'écran du site ouvert.
  const setSection = (s: Section) => { if (cheminSite(window.location.pathname)) navigate('/forge'); choisirSection(s) }
  // Documentation (#588) : la page ouverte dans Forge ; un lien vers une page (tâche, Léo, site) l'ouvre ici.
  const [page, setPage] = useState<number | null>(lien.page)
  const allerPages = (chemin: string) => {
    const m = chemin.match(/\/pages(?:\/(\d+))?(?:[?#]|$)/)
    if (m) { setPage(m[1] ? Number(m[1]) : null); setSection('documentation'); return }
    ouvrirPOP(resolvePath(chemin, app.map?.id))
  }
  useEffect(() => {
    const clic = (e: MouseEvent) => {
      const a = (e.target as Element | null)?.closest?.('a[href]') as HTMLAnchorElement | null
      const href = a?.getAttribute('href') ?? ''
      const m = href.match(/^(?:\/map\/\d+)?\/pages\/(\d+)(?:[?#]|$)/)
      if (!m || e.defaultPrevented || e.button !== 0) return
      e.preventDefault(); setPage(Number(m[1])); setSection('documentation')
    }
    document.addEventListener('click', clic)
    return () => document.removeEventListener('click', clic)
  }, [])
  // « Prendre la prochaine tâche » (#445) : l'écran Agents s'ouvre avec cette tâche choisie.
  const [tacheCible, setTacheCible] = useState<number | null>(null)
  // Chaque clic sur « Prendre » (#570) : la page Agents fait démarrer l'IA sur la tâche. Numéro unique (heure du clic, #668) :
  // la page Agents retient le dernier envoyé, même si Forge est rechargé entre-temps.
  const [demande, setDemande] = useState(0)
  // Questions à boutons des IA (#590) : repère sur « Agents » et notification quand une nouvelle arrive ailleurs.
  const { enAttente: questionsIA } = useQuestionsIA(app.map?.id)
  const nbQuestions = useRef(0)
  useEffect(() => {
    const n = questionsIA.length
    if (n > nbQuestions.current && section !== 'agents') app.toast(tr("{0} vous pose une question.", [questionsIA[n - 1].agent ?? tr("Votre IA")]), false, { label: tr("Voir"), run: () => setSection('agents') })
    nbQuestions.current = n
  }, [questionsIA.length])
  const [leo, setLeo] = useState(false)
  const allerLeo = (to: string) => {
    if (to.startsWith('forge:')) { const sec = to.slice(6) as Section; if (sec === 'accueil') setVue('map'); setSection(sec); return }
    const p = resolvePath(to, app.map?.id, app.studio?.id)
    if (p.startsWith('/')) ouvrirPOP(p); else ouvrirExterne(p)
  }
  const prendre = (n: number) => { setMission(null); setTacheCible(n); setDemande(Date.now()); setSection('agents') }
  // « Faire un retour » (#592) : le retour part à une IA, page Agents, qui le met en forme et crée la tâche.
  const [mission, setMission] = useState<Mission | null>(null)
  const envoyerAIA = (titre: string, consigne: string) => { setTacheCible(null); setMission({ n: Date.now(), titre, consigne }); setSection('agents') }
  useEffect(() => {
    if (!lien.map) return
    app.setMapId(lien.map)
    history.replaceState(null, '', '/forge')
  }, [])
  const [etat, setEtat] = useState('…')
  const [liaison, setLiaison] = useState<Liaison>(null)

  const lire = useCallback(async () => {
    if (!invoke) return
    try {
      setEtat(await invoke<string>('etat_relais'))
      setLiaison(await invoke<Liaison>('liaison'))
    } catch { /* relais indisponible : on réessaie au prochain tour */ }
  }, [invoke])
  useEffect(() => { lire(); const t = setInterval(lire, 2000); return () => clearInterval(t) }, [lire])
  // Projet ouvert dans UEFN (#538), pour dire quand il n'est pas celui de la map choisie. Plus lent : toutes les 10 s.
  const [projetOuvert, setProjetOuvert] = useState<string | null>(null)
  const [projetLu, setProjetLu] = useState(false)
  useEffect(() => {
    if (!invoke) return
    const f = () => invoke<string | null>('projet_ouvert').then(p => { setProjetOuvert(p); setProjetLu(true) }).catch(() => {})
    f(); const t = setInterval(f, 10000); return () => clearInterval(t)
  }, [invoke])
  // Écran d'ouverture (#537) : « Que voulez-vous faire ? » à chaque lancement, sauf lien d'ouverture du site (#297) ou
  // réglage « ne plus afficher » (préférence du compte). Ensuite, l'Accueil montre la map choisie, ou tout (« Gérer »).
  const [ouverture, setOuverture] = useState<boolean | null>(lien.map || site ? false : null)
  useEffect(() => { if (ouverture === null && app.me) setOuverture(app.me.ui_prefs?.forge_ouverture !== false) }, [app.me, ouverture])
  const [vue, setVue] = useState<'map' | 'gerer'>('map')
  // F5 recharge Forge, comme l'ancien menu de Windows.
  useEffect(() => {
    const f = (e: KeyboardEvent) => { if (e.key === 'F5') { e.preventDefault(); location.reload() } }
    window.addEventListener('keydown', f); return () => window.removeEventListener('keydown', f)
  }, [])

  // Ouverte dans un navigateur : page de téléchargement de Forge (#80).
  if (!invoke) return <Telecharger />

  // Sans Pro (#404) : Forge reste le relais UEFN (Accueil, Réglages) ; les écrans de construction montrent l'offre Pro.
  const pro = app.me?.forge !== false
  const reserve = !pro && section !== 'accueil' && section !== 'reglages'

  const relie = !!liaison && memeServeur(liaison.serveur, location.origin) && codeEtat(etat) !== 'non_relie'
  const projetCourant = (liaison?.liens ?? []).find(l => app.map && l.map.toLowerCase() === app.map.name.toLowerCase())?.projet
  // UEFN ouvert sur le projet d'une autre map reliée que la map choisie (#538) : son nom et sa map.
  const lienOuvert = projetOuvert ? (liaison?.liens ?? []).find(l => l.projet.toLowerCase() === projetOuvert.toLowerCase()) : undefined
  const ailleurs = codeEtat(etat) === 'connecte' && projetCourant && lienOuvert && lienOuvert.projet.toLowerCase() !== projetCourant.toLowerCase()
    ? { nom: nomDossier(lienOuvert.projet), mapId: app.me?.studios.flatMap(s => s.maps).find(m => m.name.toLowerCase() === lienOuvert.map.toLowerCase())?.id ?? null }
    : null
  const ongletSite = site ? navSite(app).flatMap(g => g[2]).filter(([p]) => site === p || site.startsWith(p + '/')).sort((a, b) => b[0].length - a[0].length)[0] : undefined
  const titre = site ? ongletSite?.[1] ?? 'POP' : section === 'reglages' ? tr("Réglages") : SECTIONS.find(s => s[0] === section)?.[1]
  // Présence (#609) : la section ouverte dans Forge, vue par les autres membres dans leur section Équipe.
  useEffect(() => { app.send({ t: 'place', place: tr("Forge · {0}", [titre ?? '']), page: 'forge-' + section }) }, [titre, section, app.map?.id])
  // Choisir une map (écran d'ouverture, #537) : elle devient la map de travail ; UEFN s'ouvre sur son projet s'il est fermé.
  const choisirMap = async (mapId: number, nom: string) => {
    app.setMapId(mapId); setVue('map'); setSection('accueil'); setOuverture(false)
    const projet = (liaison?.liens ?? []).find(l => l.map.toLowerCase() === nom.toLowerCase())?.projet
    if (projet && codeEtat(etat) !== 'connecte') {
      try { app.toast(await lancerUefn(invoke, projet)) } catch (e: any) { app.toast(String(e?.message ?? e), true) }
    }
  }
  if (ouverture === null) return null
  if (ouverture) return <div className="forge-shell">
    <TitleBar invoke={invoke} />
    <div className={'app forge forge-ouverture-app' + (app.dark ? ' dark' : '')}>
      <Ouverture invoke={invoke} liaison={liaison} choisir={choisirMap} gerer={() => { setVue('gerer'); setSection('accueil'); setOuverture(false) }} />
    </div>
  </div>

  return <div className="forge-shell">
  <TitleBar invoke={invoke} />
  <div className={'app forge' + (app.dark ? ' dark' : '')}>
    <aside className="side">
      <div className="brand" style={{ flexDirection: 'column', alignItems: 'center', gap: 4 }}>
        <img src="/logo.png" alt="POP" style={{ height: 40 }} />
        <span style={{ fontSize: 12, letterSpacing: '.14em', textTransform: 'uppercase', color: 'rgb(163,163,163)' }}>Forge</span>
      </div>
      <MapPicker />
      <NavForge section={site ? null : section} site={site} aller={setSection} pro={pro} badges={{ agents: questionsIA.length }} />
      <div style={{ flex: 1 }} />
      {/* #576 : lien Discord comme sur le site ; dans Forge, la navigation vers un site externe l'ouvre dans le
          navigateur du système (autorise() de forge/src/main.rs), jamais dans la fenêtre de Forge. */}
      <a className="discord-lien" href={DISCORD} title={tr("Rejoindre le Discord de POP")} aria-label={tr("Rejoindre le Discord de POP")} onClick={e => { e.preventDefault(); ouvrirExterne(DISCORD) }}>
        <svg width="20" height="20" viewBox="0 0 24 24" aria-hidden="true"><path fill="#5865F2" d="M20.32 4.37a19.8 19.8 0 0 0-4.89-1.52.07.07 0 0 0-.08.04c-.21.38-.44.87-.61 1.25a18.3 18.3 0 0 0-5.49 0 12.6 12.6 0 0 0-.62-1.25.08.08 0 0 0-.08-.04 19.7 19.7 0 0 0-4.88 1.52.07.07 0 0 0-.03.03C.53 9.05-.32 13.58.1 18.06a.08.08 0 0 0 .03.06 19.9 19.9 0 0 0 5.99 3.03.08.08 0 0 0 .08-.03c.46-.63.87-1.3 1.23-1.99a.08.08 0 0 0-.04-.11 13.1 13.1 0 0 1-1.87-.89.08.08 0 0 1-.01-.13l.37-.29a.07.07 0 0 1 .08-.01c3.93 1.79 8.18 1.79 12.06 0a.07.07 0 0 1 .08.01l.37.29a.08.08 0 0 1-.01.13c-.6.35-1.22.65-1.87.89a.08.08 0 0 0-.04.11c.36.7.77 1.36 1.23 1.99a.08.08 0 0 0 .08.03 19.8 19.8 0 0 0 6-3.03.08.08 0 0 0 .03-.06c.5-5.18-.84-9.67-3.55-13.66a.06.06 0 0 0-.03-.03ZM8.02 15.33c-1.18 0-2.16-1.08-2.16-2.42 0-1.33.96-2.42 2.16-2.42 1.21 0 2.18 1.1 2.16 2.42 0 1.34-.96 2.42-2.16 2.42Zm7.97 0c-1.18 0-2.15-1.08-2.15-2.42 0-1.33.95-2.42 2.15-2.42 1.21 0 2.18 1.1 2.16 2.42 0 1.34-.95 2.42-2.16 2.42Z"/></svg>
        <span className="lbl">Discord</span>
      </a>
      <ProfileMenu invoke={invoke} onReglages={() => setSection('reglages')} actif={section === 'reglages'} />
    </aside>
    <div className="main">
      <div className="top" style={{ display: 'flex', alignItems: 'center', flexWrap: 'wrap' }}>
        <div className="forge-crumb" style={{ display: 'flex', gap: 8 }}><span className="muted">Forge</span><span className="muted">/</span><span>{titre}</span></div>
        <span className="badge" title={tr("État du relais")}><span aria-hidden="true" style={{ width: 8, height: 8, borderRadius: '50%', background: ailleurs ? 'var(--accent)' : relie ? 'var(--tg)' : 'var(--red)' }} />{ailleurs ? nomDossier(projetCourant!) + ' · ' + tr("UEFN ouvert sur {0}", [ailleurs.nom]) : relie && projetCourant ? nomDossier(projetCourant) + ' · ' + libelleEtat(etat) : libelleEtat(etat)}</span>
        <div style={{ flex: 1 }} />
        <Cloche />
        <button className="iconbtn" aria-label={app.dark ? tr("Thème clair") : tr("Thème sombre")} onClick={app.toggleDark}>{app.dark ? <Sun size={20} strokeWidth={1.5} /> : <Moon size={20} strokeWidth={1.5} />}</button>
      </div>
      <div className="scroll" id="contenu" tabIndex={-1}>
      {site ? <>
        <ForgeDictee invoke={invoke} />
        <Didacticiel key={site} page={site.match(/^\/map\/\d+\/?([^/]*)/)?.[1] || (site.startsWith('/map/') ? 'dashboard' : site.split('/')[1])} />
        {app.map && site.startsWith('/map/') && <BandeauNonEnregistreMap />}
        <Routes location={{ ...loc, pathname: site }}>{siteRoutes()}</Routes>
      </> : <main className={'content forge-contenu' + ((section === 'agents' || section === 'plan') && !reserve ? ' plein' : '')}>
        <MajForge invoke={invoke} />
        {(section === 'accueil' || section === 'reglages') && <AdresseRelais invoke={invoke} liaison={liaison} relire={lire} />}
        <ForgeDictee invoke={invoke} />
        {!reserve && section !== 'reglages' && <Didacticiel page={'forge-' + section} />}
        {app.map && section !== 'reglages' && !reserve && <Bandeau mapId={app.map.id} etat={etat} aller={setSection} invoke={invoke} projet={projetCourant} ailleurs={ailleurs} />}
        {app.map && !reserve && <BandeauNonEnregistreMap />}
        {reserve ? <ForgePro />
          : section === 'accueil' ? (vue === 'map' && app.map
            ? <AccueilMap invoke={invoke} etat={etat} liaison={liaison} ouvert={projetOuvert} projetLu={projetLu} pro={pro} aller={setSection} prendre={prendre} envoyerAIA={envoyerAIA} ouvrirPage={id => allerPages(id ? `/pages/${id}` : '/pages')} changer={() => setOuverture(true)} gerer={() => setVue('gerer')} />
            : <Accueil invoke={invoke} etat={etat} liaison={liaison} relie={relie} relire={lire} pro={pro} aller={setSection} prendre={prendre} retour={app.map ? () => setVue('map') : undefined} />)
          : section === 'reglages' ? <Reglages invoke={invoke} />
          : section === 'agents' ? (app.map ? <ForgeAgents mapId={app.map.id} tache={mission ? null : tacheCible ?? (app.map.id === lien.map ? lien.tache : null)} demande={tacheCible ? demande : undefined} mission={mission} invoke={invoke} /> : <p className="muted">{tr("Choisissez une map.")}</p>)
          : section === 'equipe' ? (app.map ? <ForgeEquipe mapId={app.map.id} ouvrir={ouvrirPOP} /> : <p className="muted">{tr("Choisissez une map.")}</p>)
          : section === 'verifier' ? (app.map ? <div className="stack" style={{ gap: 18 }}><ForgeVerifications mapId={app.map.id} ouvrir={ouvrirPOP} /><ForgeAudit mapId={app.map.id} /><ForgeScenarios mapId={app.map.id} capturer={() => captureJeu(invoke)} /></div> : <p className="muted">{tr("Choisissez une map.")}</p>)
          : section === 'plan' ? (app.map ? <Plan2D /> : <p className="muted">{tr("Choisissez une map.")}</p>)
          : section === 'documentation' ? (app.map ? <NavPagesCtx.Provider value={{ pid: page ? String(page) : undefined, aller: allerPages }}><Pages /></NavPagesCtx.Provider> : <p className="muted">{tr("Choisissez une map.")}</p>)
          : section === 'bibliotheque' ? <Bibliotheque mapId={app.map?.id ?? null} studioId={app.studio?.id ?? null} />
          : section === 'outils' ? (app.map ? <ForgeOutils mapId={app.map.id} allerAgents={() => setSection('agents')} invoke={invoke} /> : <p className="muted">{tr("Choisissez une map.")}</p>)
            : <AVenir section={section} titre={titre ?? ''} />}
      </main>}
      </div>
    </div>
    {/* Léo dans Forge (#587) : même bouton et même panneau que le site ; les écrans de Forge s'ouvrent ici, le site et
        les liens externes dans le navigateur du système. */}
    {app.map && !leo && <button className="popy-fab" aria-label={tr("Léo, assistant intégré")} data-tip={tr("Léo, votre assistant")} onClick={() => setLeo(true)}><LeoVisage size={56} /></button>}
    {leo && <GuideDrawer forge naviguer={allerLeo} onClose={() => setLeo(false)} />}
    <CreateHost />
  </div>
  </div>
}

/** Barre de titre de Forge (retour de Kl1600 du 24/11) : remplace le cadre et le menu de Windows. Glisser déplace la
 * fenêtre, un double-clic l'agrandit ; boutons réduire, agrandir et fermer à droite, comme sous Windows. */
function TitleBar({ invoke }: { invoke: Invoke }) {
  const fen = (action: string) => { invoke('fenetre', { action }).catch(() => {}) }
  return <div className="forge-titlebar" onMouseDown={e => { if (e.button === 0 && e.detail === 1 && !(e.target as HTMLElement).closest('button')) fen('deplacer') }}
    onDoubleClick={e => { if (!(e.target as HTMLElement).closest('button')) fen('agrandir') }}>
    <span className="forge-titlebar-nom">POP Forge</span>
    <div style={{ flex: 1 }} />
    <button aria-label={tr("Réduire")} title={tr("Réduire")} onClick={() => fen('reduire')}><Minus size={16} strokeWidth={1.5} /></button>
    <button aria-label={tr("Agrandir")} title={tr("Agrandir")} onClick={() => fen('agrandir')}><Square size={13} strokeWidth={1.5} /></button>
    <button className="fermer" aria-label={tr("Fermer")} title={tr("Fermer")} onClick={() => fen('fermer')}><X size={17} strokeWidth={1.5} /></button>
  </div>
}

/** Sélecteur de map sur le modèle de celui du site (groupes perso et studios, map ouverte cochée). Forge ne gère pas
 * les maps (décision du 24/11) : créer, renommer ou déplacer se fait dans POP. */
function MapPicker() {
  const app = useApp()
  const [ouvert, setOuvert] = useState(false)
  const btn = useRef<HTMLButtonElement>(null)
  const pop = useRef<HTMLDivElement>(null)
  const [pos, setPos] = useState({ top: 0, left: 0, width: 280 })
  useLayoutEffect(() => {
    if (!ouvert || !btn.current) return
    // Comme sur le site (#539, #549) : à droite de la barre latérale, aligné sur le haut du bouton, s'il y a la place.
    const r = cssRect(btn.current)
    const side = btn.current.closest('.side')
    const sr = side ? cssRect(side) : null
    const vw = window.innerWidth / r.k, vh = window.innerHeight / r.k, w = Math.max(320, r.width)
    if (sr && sr.right + 8 + w <= vw - 8) setPos({ top: Math.max(8, Math.min(r.top, vh - 540)), left: sr.right + 8, width: w })
    else setPos({ top: r.bottom + 6, left: r.left, width: Math.max(280, r.width) })
  }, [ouvert])
  useEffect(() => {
    if (!ouvert) return
    const down = (e: MouseEvent) => { if (!pop.current?.contains(e.target as Node) && !btn.current?.contains(e.target as Node)) setOuvert(false) }
    const key = (e: KeyboardEvent) => { if (e.key === 'Escape') setOuvert(false) }
    document.addEventListener('mousedown', down); document.addEventListener('keydown', key)
    return () => { document.removeEventListener('mousedown', down); document.removeEventListener('keydown', key) }
  }, [ouvert])
  const studios = app.me?.studios ?? []
  // Glisser une map vers un autre groupe la déplace, après confirmation (comme sur le site, #549).
  const [drag, setDrag] = useState<Drag | null>(null)
  const [over, setOver] = useState<number | null>(null)
  const [attente, setAttente] = useState<Pending | null>(null)
  const deposer = async (to: number) => {
    const d = drag; setDrag(null); setOver(null)
    if (!d || d.from === to) return
    setOuvert(false)
    try { setAttente(await previewMove(d, to)) } catch (er: any) { app.toast(er.message, true) }
  }
  if (!studios.length) return null
  return <div className="mapsw lbl">
    {attente && app.me && <ConfirmMove p={attente} studios={app.me.studios} onClose={() => setAttente(null)} />}
    <button ref={btn} className="mapsw-btn" onClick={() => setOuvert(o => !o)} aria-haspopup="menu" aria-expanded={ouvert} title={tr("Changer de map")}>
      <span className="mapsw-txt"><b>{app.map?.name ?? tr("Choisir une map")}</b><small>{app.studio ? studioName(app.studio) : ''}</small></span>
      <ChevronsUpDown size={16} strokeWidth={1.75} />
    </button>
    {ouvert && <div ref={pop} className="mapsw-pop" role="menu" style={{ top: pos.top, left: pos.left, width: pos.width }}>
      {studios.map(s => { const peut = isAdmin(s) && !!drag && drag.from !== s.id; return <div key={s.id}
        className={'mapsw-group' + (peut ? ' drop-ok' : '') + (peut && over === s.id ? ' drop-over' : '')}
        onDragOver={e => { if (!peut) return; e.preventDefault(); e.dataTransfer.dropEffect = 'move'; if (over !== s.id) setOver(s.id) }}
        onDragLeave={e => { if (!e.currentTarget.contains(e.relatedTarget as Node | null) && over === s.id) setOver(null) }}
        onDrop={e => { if (!peut) return; e.preventDefault(); deposer(s.id) }}>
        <div className="mapsw-studio">
          <span className="mapsw-gico">{s.personal ? <User size={14} /> : <Building2 size={14} />}</span>
          <span className="mapsw-gname">{s.personal ? tr('Mes maps (seul)') : s.name}</span>
          {!s.personal && <span className="mapsw-role">{ROLES[s.role] ?? s.role}</span>}
          <span className="mapsw-count">{s.maps.length}</span>
        </div>
        {s.maps.map(m => { const cur = m.id === app.map?.id; return <div key={m.id} className="mapsw-row">
          <button role="menuitem" aria-current={cur ? 'true' : undefined} className={'mapsw-item' + (cur ? ' on' : '') + (drag?.id === m.id ? ' dragging' : '')} onClick={() => { setOuvert(false); app.setMapId(m.id) }}
            draggable={isAdmin(s)} title={isAdmin(s) && studios.length > 1 ? tr('Glissez la map vers un autre groupe pour la déplacer') : undefined}
            onDragStart={e => { e.dataTransfer.effectAllowed = 'move'; e.dataTransfer.setData('text/plain', String(m.id)); setDrag({ id: m.id, name: m.name, from: s.id }) }}
            onDragEnd={() => { setDrag(null); setOver(null) }}>
            <span>{m.name}</span>{cur && <em className="mapsw-cur"><Check size={13} />{tr('Ouverte')}</em>}
          </button>
        </div> })}
        {s.maps.length === 0 && <div className="mapsw-empty">{s.personal ? tr('Les maps que vous faites seul.') : tr('Aucune map dans ce studio.')}</div>}
      </div> })}
      <div className="mapsw-foot">
        <button role="menuitem" className="mapsw-item" onClick={() => { setOuvert(false); ouvrirPOP('/parametres?onglet=maps') }}><ExternalLink size={15} /><span>{tr("Gérer les maps dans POP")}</span></button>
      </div>
    </div>}
  </div>
}

/** Profil en bas de la barre latérale, avec son menu (comme sur le site) : Réglages y est rangé. */
function ProfileMenu({ invoke, onReglages, actif }: { invoke: Invoke; onReglages: () => void; actif: boolean }) {
  const version = useVersionForge(invoke)
  const app = useApp()
  const [ouvert, setOuvert] = useState(false)
  const ref = useRef<HTMLDivElement>(null)
  const menu = useRef<HTMLDivElement>(null)
  const bouton = useRef<HTMLButtonElement>(null)
  // Comme sur le site (#539, #549) : à droite de la barre latérale, aligné sur le bas du bouton ; sinon au-dessus.
  const [place, setPlace] = useState<React.CSSProperties | undefined>(undefined)
  useLayoutEffect(() => {
    if (!ouvert || !bouton.current || !menu.current) { setPlace(undefined); return }
    const r = cssRect(bouton.current)
    const side = bouton.current.closest('.side')
    const sr = side ? cssRect(side) : null
    const h = menu.current.offsetHeight, w = menu.current.offsetWidth
    const vw = window.innerWidth / r.k
    setPlace(sr && sr.right + 8 + w <= vw - 8 ? { left: sr.right + 8, top: Math.max(8, r.bottom - h), bottom: 'auto' } : undefined)
  }, [ouvert])
  useEffect(() => {
    if (!ouvert) return
    const f = (e: MouseEvent) => { if (!ref.current?.contains(e.target as Node)) setOuvert(false) }
    const k = (e: KeyboardEvent) => { if (e.key === 'Escape') setOuvert(false) }
    document.addEventListener('mousedown', f); document.addEventListener('keydown', k)
    return () => { document.removeEventListener('mousedown', f); document.removeEventListener('keydown', k) }
  }, [ouvert])
  const choisir = (f: () => void) => () => { setOuvert(false); f() }
  return <div ref={ref} style={{ position: 'relative' }}>
    {ouvert && <div ref={menu} role="menu" className="forge-menu" style={place}>
      {version && <div className="small muted" style={{ padding: '6px 12px 4px' }}>POP Forge {version}</div>}
      <button role="menuitem" onClick={choisir(onReglages)}>{tr("Réglages")}</button>
      <button role="menuitem" onClick={choisir(() => ouvrirPOP('/parametres?onglet=ia'))}>{tr("IA connectées")}</button>
      <button role="menuitem" onClick={choisir(() => ouvrirPOP('/nouveautes'))}>{tr("Nouveautés")}</button>
      <button role="menuitem" onClick={choisir(() => ouvrirPOP('/aide'))}>{tr("Aide et support")}</button>
      <button role="menuitem" onClick={choisir(app.toggleDark)}>{tr("Thème")}<span>{app.dark ? tr("Sombre") : tr("Clair")}</span></button>
      <hr />
      <button role="menuitem" onClick={choisir(() => invoke('action_forge', { id: 'etat' }).catch(() => {}))}>{tr("Page d'état du relais")}</button>
      <button role="menuitem" onClick={choisir(() => invoke('action_forge', { id: 'changer' }).catch(() => {}))}>{tr("Changer l'adresse de POP")}</button>
      <button role="menuitem" onClick={choisir(() => location.reload())}>{tr("Recharger")}<span>F5</span></button>
      <hr />
      <button role="menuitem" title={tr("S'ouvre dans le navigateur")} onClick={choisir(() => ouvrirSite('/parametres'))}>{tr("Mon compte")}<ExternalLink size={14} /></button>
      <button role="menuitem" title={tr("S'ouvre dans le navigateur")} onClick={choisir(() => ouvrirSite('/parametres'))}>{tr("Mon abonnement")}<ExternalLink size={14} /></button>
      <button role="menuitem" onClick={choisir(async () => { await deconnecter(); location.reload() })}>{tr("Se déconnecter")}</button>
    </div>}
    <button ref={bouton} className={'forge-profil' + (ouvert || actif ? ' on' : '')} aria-haspopup="menu" aria-expanded={ouvert} onClick={() => setOuvert(o => !o)}>
      <span aria-hidden="true" className="forge-avatar">{(app.me?.user.name ?? '?').slice(0, 1).toUpperCase()}</span>
      <span style={{ flex: 1, minWidth: 0, display: 'flex', flexDirection: 'column', lineHeight: 1.25, textAlign: 'left' }}>
        <span style={{ overflow: 'hidden', textOverflow: 'ellipsis', whiteSpace: 'nowrap' }}>{app.me?.user.name}</span>
        <span style={{ fontSize: 12, color: 'rgb(163,163,163)' }}>{app.me?.plan === 'pro' ? tr("Abonnement Pro") : tr("Compte POP")}</span>
      </span>
      <ChevronsUpDown size={16} color="rgb(163,163,163)" />
    </button>
  </div>
}

/** Cloche : les notifications du compte (les mêmes que sur le site), lues dans Forge ; seul le lien d'une
 * notification ouvre POP dans le navigateur (retour de Kl1600 du 24/11). */
function Cloche() {
  const { data, reload } = useLoad<{ unread: number; items: { id: number; text: string; link: string; read: boolean; at: string }[] }>('/api/notifications', [])
  const [ouvert, setOuvert] = useState(false)
  const ref = useRef<HTMLDivElement>(null)
  useEffect(() => { const t = setInterval(reload, 30000); return () => clearInterval(t) }, [reload])
  useEffect(() => {
    if (!ouvert) return
    reload()
    const f = (e: MouseEvent) => { if (!ref.current?.contains(e.target as Node)) setOuvert(false) }
    const k = (e: KeyboardEvent) => { if (e.key === 'Escape') setOuvert(false) }
    document.addEventListener('mousedown', f); document.addEventListener('keydown', k)
    return () => { document.removeEventListener('mousedown', f); document.removeEventListener('keydown', k) }
  }, [ouvert])
  const n = data?.unread ?? 0
  const toutLu = async () => { await api.post('/api/notifications/read').catch(() => {}); reload() }
  return <div ref={ref} style={{ position: 'relative' }}>
    <button className="iconbtn" style={{ position: 'relative' }} aria-haspopup="dialog" aria-expanded={ouvert} aria-label={n ? tr("Notifications : {0} nouvelle(s)", [n]) : tr("Notifications")} onClick={() => setOuvert(o => !o)}>
      <Bell size={20} strokeWidth={1.5} />
      {n > 0 && <span aria-hidden="true" style={{ position: 'absolute', top: 8, right: 9, width: 8, height: 8, borderRadius: '50%', background: '#ED753E' }} />}
    </button>
    {ouvert && <div className="forge-notifs" role="dialog" aria-label={tr("Notifications")}>
      <div className="forge-notifs-tete"><b>{tr("Notifications")}</b>{n > 0 && <button className="linkbtn" onClick={toutLu}>{tr("Tout marquer comme lu")}</button>}</div>
      {!data?.items.length ? <p className="muted small" style={{ margin: 0, padding: '18px 14px' }}>{tr("Aucune notification.")}</p>
        : <div className="forge-notifs-liste">{data.items.slice(0, 30).map(x => <div key={x.id} className={'forge-notif' + (x.read ? '' : ' nouv')}>
          <span aria-hidden="true" className="forge-notif-point" />
          <span style={{ flex: 1, minWidth: 0 }}><span>{x.text}</span><span className="small muted" style={{ display: 'block' }}>{ago(x.at)}</span></span>
          {x.link && <button className="iconbtn" title={tr("Ouvrir")} aria-label={tr("Ouvrir")} onClick={() => ouvrirPOP(x.link)}><ExternalLink size={15} /></button>}
        </div>)}</div>}
    </div>}
  </div>
}

function AVenir({ section, titre }: { section: Section; titre: string }) {
  const [texte, issues] = A_VENIR[section] ?? ['', '']
  return <div className="stack">
    <h1 className="forge-h1">{titre}</h1>
    <p className="muted" style={{ margin: 0 }}>{texte}</p>
    <p className="small muted" style={{ margin: 0 }}>{tr("Écran à venir")} · {issues}</p>
  </div>
}

function Reglages({ invoke }: { invoke: Invoke | null }) {
  const app = useApp()
  const version = useVersionForge(invoke)
  const [verif, setVerif] = useState<'' | 'encours' | 'ajour'>('')
  const verifier = async () => {
    if (!invoke) return
    setVerif('encours')
    try {
      const n = await invoke<{ version: string; notes?: string } | null>('maj_etat')
      if (n) { window.dispatchEvent(new CustomEvent('pop-forge-maj', { detail: n })); setVerif('') } else setVerif('ajour')
    } catch (e: any) { setVerif(''); app.toast(String(e), true) }
  }
  // Journal sur le disque (#597) : un Forge plus ancien n'a pas ces commandes.
  const journalIndisponible = (e: unknown) => /not found|introuvable/i.test(String(e)) ? tr("Mettez Forge à jour pour accéder à son journal.") : String(e)
  const copierDiagnostic = async (avecJournal: boolean) => {
    const d = app.map ? await api.get(`/api/maps/${app.map.id}/diagnostic`).catch(() => null) : null
    const lignes = [`POP Forge ${version ?? '(version inconnue)'} · ${navigator.userAgent}`, `Serveur : ${location.origin}`, `Map : ${app.map?.name ?? '—'}`, ...(d?.problems ?? []).map((p: any) => `- ${p.title}`)]
    if (avecJournal && invoke) {
      try {
        const j = await invoke<string>('journal_dernieres_lignes', { n: 200 })
        lignes.push('', tr("Journal de Forge (dernières lignes) :"), j || tr("(journal vide)"))
      } catch (e) { app.toast(journalIndisponible(e), true); return }
    }
    const txt = lignes.join('\n')
    try { await navigator.clipboard.writeText(txt); app.toast(avecJournal ? tr("Diagnostic et journal copiés") : tr("Diagnostic copié")) } catch { app.toast(txt) }
  }
  const ligne = (label: string, detail: string, action: React.ReactNode) =>
    <div className="li"><span style={{ flex: 1, display: 'flex', flexDirection: 'column', lineHeight: 1.35 }}><span>{label}</span>{detail && <span className="small muted">{detail}</span>}</span>{action}</div>
  return <div className="stack" style={{ gap: 28 }}>
    <h1 className="forge-h1">{tr("Réglages")}</h1>
    <section>
      <h2 className="forge-h2">{tr("Compte")}</h2>
      {ligne(app.me?.user.name ?? '', app.me?.user.email ?? '', <button className="linkbtn" onClick={() => ouvrirSite('/parametres')}>{tr("Gérer dans POP")}</button>)}
      {ligne(tr("IA connectées"), tr("Les mêmes que dans POP : clés, lecture seule"), <button className="linkbtn" onClick={() => ouvrirPOP('/parametres?onglet=ia')}>{tr("Gérer dans POP")}</button>)}
    </section>
    {/* Réglages rangés par catégories (#768). */}
    <section>
      <h2 className="forge-h2">{tr("Apparence")}</h2>
      {ligne(tr("Langue"), tr("Aussi la langue de la dictée"), <LangPicker app />)}
      {ligne(tr("Thème"), '', <button className="btn" onClick={app.toggleDark}>{app.dark ? tr("Sombre") : tr("Clair")}</button>)}
      {ligne(tr("Écran d'ouverture"), tr("« Que voulez-vous faire ? » à chaque lancement de Forge"), <input type="checkbox" aria-label={tr("Écran d'ouverture")} checked={app.me?.ui_prefs?.forge_ouverture !== false} onChange={async e => {
        try { await api.put('/api/me/ui-prefs', { ...(app.me?.ui_prefs ?? {}), forge_ouverture: e.target.checked }); await app.reload() } catch (er: any) { app.toast(er.message, true) }
      }} />)}
      {ligne(tr("Didacticiels"), tr("Les bulles d’aide de chaque écran de Forge, vues une fois"), <button className="btn" disabled={!(app.me?.ui_prefs?.tours ?? []).some((t: string) => t.startsWith('forge-'))} onClick={async () => {
        // Comme Paramètres → Affichage sur le site (#533) ; ici, seulement les écrans de Forge (#542).
        const all = { ...(app.me?.ui_prefs ?? {}), tours: (app.me?.ui_prefs?.tours ?? []).filter((t: string) => !t.startsWith('forge-')) }
        try { await api.put('/api/me/ui-prefs', all); await app.reload(); app.toast(tr("Les didacticiels reviendront au prochain passage sur chaque écran de Forge.")) } catch (e: any) { app.toast(e.message, true) }
      }}>{tr("Revoir les didacticiels")}</button>)}
    </section>
    <section>
      <h2 className="forge-h2">{tr("Dictée vocale")}</h2>
      {ligne(tr("Raccourci"), tr("Gardez le raccourci appuyé dans un champ pour dicter ; transcrit sur votre PC"), <select className="field" style={{ width: 'auto' }} aria-label={tr("Raccourci de la dictée")} defaultValue={raccourci()} onChange={e => { choisirRaccourci(e.target.value as Raccourci); app.toast(tr("Raccourci de la dictée : {0}", [RACCOURCIS[e.target.value as Raccourci]])) }}>
        {Object.entries(RACCOURCIS).map(([k, v]) => <option key={k} value={k}>{v}</option>)}
      </select>)}
    </section>
    <section>
      <h2 className="forge-h2">{tr("Mises à jour")}</h2>
      {ligne(tr("Version"), version ? `POP Forge ${version}` : tr("Version inconnue : réinstallez Forge depuis pop-uefn.com/forge"), version && <button className="btn" disabled={verif === 'encours'} onClick={verifier}>{verif === 'encours' ? tr("Vérification…") : tr("Vérifier les mises à jour")}</button>)}
      {verif === 'ajour' && <p className="small" role="status" style={{ margin: '6px 0 0' }}>{tr("Forge est à jour.")}</p>}
    </section>
    <section>
      <h2 className="forge-h2">{tr("Aide")}</h2>
      {ligne(tr("Diagnostic"), tr("État de Forge, du relais et de la map, à coller dans une demande d’aide. Le journal reste sur votre PC."), <span style={{ display: 'flex', gap: 8, flexWrap: 'wrap', justifyContent: 'flex-end' }}>
        <button className="btn" onClick={() => copierDiagnostic(false)}>{tr("Copier le diagnostic")}</button>
        {invoke && <button className="btn" onClick={() => copierDiagnostic(true)}>{tr("Copier les dernières lignes")}</button>}
        {invoke && <button className="btn" onClick={() => invoke('journal_ouvrir_dossier').catch(e => app.toast(journalIndisponible(e), true))}>{tr("Ouvrir le dossier des journaux")}</button>}
      </span>)}
    </section>
    <section>
      <h2 className="forge-h2">{tr("Nouveautés")}</h2>
      {nouveautes().slice(0, 6).map(n => <div key={n.version} className="li" style={{ alignItems: 'flex-start' }}>
        <span style={{ flex: 1 }}><b>{n.version}</b>{n.version === version && <span className="small muted"> · {tr("installée")}</span>}<span className="small muted"> · {n.date}</span>
          <ul className="small" style={{ margin: '4px 0 0', paddingLeft: 18 }}>{n.lignes.map((l, i) => <li key={i}>{l}</li>)}</ul></span>
      </div>)}
    </section>
  </div>
}

/** Accueil (retour de Kl1600 du 24/11) : toutes les maps du compte, celles du site, chacune avec son projet UEFN ;
 * relier une map à un projet trouvé tout seul (Documents, projets récents d'UEFN, projet ouvert) ou choisi avec
 * « Parcourir… » ; plusieurs projets reliés à la fois. Forge ne crée pas de map : « Créer la map dans POP » ouvre le
 * site (critère 7 de #78). */
function Accueil({ invoke, etat, liaison, relire, pro, aller, prendre, retour }: { invoke: Invoke; etat: string; liaison: Liaison; relie: boolean; relire: () => Promise<void>; pro: boolean; aller: (s: Section) => void; prendre: (n: number) => void; retour?: () => void }) {
  const app = useApp()
  const [ouvert, setOuvert] = useState<string | null>(null)
  const [projets, setProjets] = useState<string[]>([])
  const [occupe, setOccupe] = useState<string | null>(null)
  const [msg, setMsg] = useState<{ ok: boolean; texte: string } | null>(null)
  const [choix, setChoix] = useState<Record<number, string>>({})
  const [ouverte, setOuverte] = useState<number | null>(null)
  const demarrage = useDemarrageUefn(etat)

  // Vrai après la première détection du projet ouvert (#445) : avant, les boutons ne devinent pas le contexte.
  const [projetsLus, setProjetsLus] = useState(false)
  const chercher = useCallback(async () => {
    try {
      const [o, l] = await Promise.all([invoke<string | null>('projet_ouvert'), invoke<string[]>('projets')])
      setOuvert(o); setProjets([...new Set([...(o ? [o] : []), ...l])])
    } catch (e: any) { setMsg({ ok: false, texte: String(e) }) }
    setProjetsLus(true)
  }, [invoke])
  // Toutes les 30 s : un projet créé dans UEFN apparaît sans « Actualiser » (#153).
  useEffect(() => { chercher(); const t = setInterval(chercher, 30000); return () => clearInterval(t) }, [chercher])

  const studios = (app.me?.studios ?? []).filter(s => ['member', 'admin', 'owner'].includes(s.role))
  const maps = studios.flatMap(s => s.maps.map(m => ({ id: m.id, nom: m.name, studio: studioName(s) })))
  const liens = (liaison && memeServeur(liaison.serveur, location.origin) ? liaison.liens ?? [] : [])
  const projetDe = (nom: string) => liens.find(l => l.map.toLowerCase() === nom.toLowerCase())?.projet
  const relies = new Set(liens.map(l => l.projet.toLowerCase()))
  const meme = (p: string, nom: string) => nomDossier(p).toLowerCase() === nom.toLowerCase()
  // Nouveaux projets UEFN (#153) : trouvés sur le PC, ni reliés ni ignorés. Forge relie tout seul ceux qui n'ont qu'une
  // map du même nom ; les autres attendent ici une réponse.
  const normal = (p: string) => p.replace(/\\/g, '/').replace(/\/+$/, '').toLowerCase()
  const ignores = new Set((liaison?.ignores ?? []).map(normal))
  const nouveaux = projets.filter(p => !relies.has(p.toLowerCase()) && !ignores.has(normal(p)))
  // Sans map du même nom : on propose de créer leur map.
  const orphelins = nouveaux.filter(p => !maps.some(m => meme(p, m.nom)))
  const proposer = (nom: string) => choix[maps.find(m => m.nom === nom)?.id ?? -1] ?? projets.find(p => meme(p, nom)) ?? (ouvert && !relies.has(ouvert.toLowerCase()) ? ouvert : '') ?? ''

  const relier = async (mapId: number, projet: string) => {
    setOccupe(String(mapId)); setMsg(null)
    try {
      const { code } = await api.post<{ code: string }>(`/api/maps/${mapId}/relay/pair`)
      const e = await invoke<string>('relier', { code, projet })
      setMsg({ ok: true, texte: tr("Relié") + ' : ' + nomDossier(projet) + ' · ' + tx(e) })
      setOuverte(null); await relire()
    } catch (e: any) { setMsg({ ok: false, texte: e?.message ?? String(e) }) } finally { setOccupe(null) }
  }
  // « Ouvrir dans UEFN » (#402) : Forge lance UEFN sur le projet relié, sans le launcher Epic ; on revérifie ensuite
  // le projet ouvert pour que le relais se relie tout seul.
  const ouvrirUefn = async (mapId: number, projet: string) => {
    setOccupe('uefn' + mapId); setMsg(null)
    try { setMsg({ ok: true, texte: await lancerUefn(invoke, projet) }) }
    catch (e: any) { setMsg({ ok: false, texte: e?.message ?? String(e) }) }
    finally { setOccupe(null) }
    let n = 0
    const t = setInterval(() => { chercher(); if (++n >= 24) clearInterval(t) }, 5000)
  }
  // « Créer les maps et relier » (#404, remplace le pop-link.exe « déjà configuré ») : POP crée dans le studio choisi
  // une map par projet trouvé sans map, et Forge les relie toutes d'un coup.
  const studioCible = studios.find(s => s.id === app.studio?.id) ?? studios[0]
  const importer = async (liste: string[], cle = 'importer') => {
    if (!studioCible) return
    setOccupe(cle); setMsg(null)
    try {
      const { code } = await api.post<{ code: string }>(`/api/studios/${studioCible.id}/relay/code`)
      const e = await invoke<string>('importer', { code, projets: liste })
      setMsg({ ok: true, texte: tx(e) })
      await app.reload(); await relire(); await chercher()
    } catch (e: any) { setMsg({ ok: false, texte: e?.message ?? String(e) }) } finally { setOccupe(null) }
  }
  const ignorer = async (projet: string) => {
    try { await invoke('ignorer', { projet }); await relire() } catch (e: any) { setMsg({ ok: false, texte: e?.message ?? String(e) }) }
  }
  const parcourir = async (mapId: number) => {
    const d = await invoke<string | null>('choisir_dossier').catch(() => null)
    if (d) setChoix(c => ({ ...c, [mapId]: d }))
  }

  return <div className="stack" style={{ gap: 32 }}>
    <div className="row" style={{ justifyContent: 'space-between', flexWrap: 'wrap', gap: 10 }}>
      <h1 className="forge-h1" style={{ margin: 0 }}>{tr("Gérer mes maps et mon studio")}</h1>
      {retour && app.map && <button className="btn" onClick={retour}>{tr("Revenir à {0}", [app.map.name])}</button>}
    </div>
    <ActionsContexte pro={pro} etat={etat} ouvert={ouvert} projetsLus={projetsLus} maps={maps} projetDe={projetDe} ouvrirUefn={ouvrirUefn} occupe={occupe} aller={aller} prendre={prendre} />
    <ForgeAssistant invoke={invoke} liens={liens} etat={etat} />

    <section id="forge-vos-maps" className="stack" style={{ gap: 10 }}>
      <div className="row" style={{ justifyContent: 'space-between', flexWrap: 'wrap', gap: 8 }}>
        <h2 className="forge-h2" style={{ margin: 0 }}>{tr("Vos maps et leurs projets UEFN")}</h2>
        <div className="row" style={{ gap: 8 }}>
          <button className="btn" onClick={() => { chercher(); app.reload(); relire() }}><RefreshCw size={16} strokeWidth={1.5} />{tr("Actualiser")}</button>
          <button className="btn" onClick={() => openCreate({ kind: 'map' })}><Plus size={16} strokeWidth={1.5} />{tr("Créer la map dans POP")}</button>
        </div>
      </div>
      <p className="small muted" style={{ margin: 0 }}>{tr("Les mêmes maps que sur le site. Reliez chacune à son projet UEFN : Forge cherche les projets dans vos Documents et parmi ceux ouverts récemment dans UEFN.")}</p>
      <div className="forge-maps">
        {maps.length === 0 && <p className="muted" style={{ margin: 0, padding: 14 }}>{tr("Aucune map pour l'instant : créez-la dans POP, elle apparaîtra ici.")}</p>}
        {maps.map(m => {
          const p = projetDe(m.nom)
          const sel = proposer(m.nom)
          return <div key={m.id} className="forge-map-ligne">
            <div className="row" style={{ gap: 12, flexWrap: 'wrap' }}>
              <span aria-hidden="true" className="forge-point" style={{ background: p ? 'var(--tg)' : 'var(--text3)' }} />
              <span style={{ flex: 1, minWidth: 0, display: 'flex', flexDirection: 'column' }}>
                <span>{m.nom} <span className="small muted">· {m.studio}</span></span>
                <span className="small muted">{p ? tr("Reliée à {0}", [nomDossier(p)]) : tr("Pas encore reliée à un projet UEFN")}</span>
              </span>
              {p && ouvert?.toLowerCase() !== p.toLowerCase() && <button className="btn pri" disabled={occupe === 'uefn' + m.id || demarrage} onClick={() => ouvrirUefn(m.id, p)}>{occupe === 'uefn' + m.id ? tr("Ouverture…") : demarrage ? tr("UEFN démarre…") : tr("Ouvrir dans UEFN")}</button>}
              {p && ouvert?.toLowerCase() === p.toLowerCase() && <span className="small muted">{tr("Ouvert dans UEFN")}</span>}
              <button className={'btn' + (p ? '' : ' pri')} onClick={() => setOuverte(ouverte === m.id ? null : m.id)}>{p ? tr("Changer de projet") : tr("Relier")}</button>
            </div>
            {ouverte === m.id && <div className="forge-ligne">
              <Selecteur label={tr("Projet UEFN pour {0}", [m.nom])} placeholder={tr("Choisir le projet UEFN…")} value={sel || undefined}
                options={[...new Set([...(sel ? [sel] : []), ...projets])].map(x => ({ value: x, label: nomDossier(x) + (ouvert === x ? ' · ' + tr("ouvert dans UEFN") : '') + (relies.has(x.toLowerCase()) ? ' · ' + tr("déjà relié") : '') }))}
                onChange={v => setChoix(c => ({ ...c, [m.id]: v }))} />
              <button className="btn" onClick={() => parcourir(m.id)}>{tr("Parcourir…")}</button>
              <button className="btn pri" disabled={!sel || occupe !== null} onClick={() => relier(m.id, sel)}>{occupe === String(m.id) ? tr("Liaison…") : tr("Relier")}</button>
            </div>}
          </div>
        })}
      </div>
      {nouveaux.length > 0 && <div className="stack" style={{ gap: 6 }}>
        <div className="row" style={{ gap: 8, flexWrap: 'wrap', justifyContent: 'space-between' }}>
          <h3 className="forge-h2" style={{ margin: 0, fontSize: 15 }}>{tr("Nouveaux projets UEFN détectés")}</h3>
          {studioCible && orphelins.length > 1 && <button className="btn" disabled={occupe !== null} onClick={() => importer(orphelins)}>{occupe === 'importer' ? tr("Liaison…") : tr("Créer les maps et relier ({0}) dans {1}", [orphelins.length, studioName(studioCible)])}</button>}
        </div>
        {nouveaux.map(o => {
          const memes = maps.filter(m => meme(o, m.nom))
          const choisi = choix[-(nouveaux.indexOf(o) + 2)]
          const mapId = Number(choisi ?? memes[0]?.id ?? 0)
          return <div key={o} className="forge-map-ligne row" style={{ gap: 12, flexWrap: 'wrap' }}>
            <span style={{ flex: 1, minWidth: 0, display: 'flex', flexDirection: 'column' }}>
              <span>{nomDossier(o)}{ouvert === o && <span className="small muted"> · {tr("ouvert dans UEFN")}</span>}</span>
              <span className="small muted">{memes.length > 1 ? tr("Plusieurs maps portent ce nom : laquelle ?") : memes.length === 1 ? tr("Relié tout seul à « {0} » dans un instant.", [memes[0].nom]) : tr("Aucune map POP de ce nom.")}</span>
            </span>
            {memes.length > 1 && <Selecteur label={tr("Map pour {0}", [nomDossier(o)])} placeholder={tr("Choisir la map…")} value={String(mapId)}
              options={memes.map(m => ({ value: String(m.id), label: m.nom + ' · ' + m.studio }))}
              onChange={v => setChoix(c => ({ ...c, [-(nouveaux.indexOf(o) + 2)]: v }))} />}
            {memes.length > 0 && <button className="btn pri" disabled={occupe !== null || !mapId} onClick={() => relier(mapId, o)}>{occupe === String(mapId) ? tr("Liaison…") : tr("Relier")}</button>}
            {memes.length === 0 && studioCible && <button className="btn pri" disabled={occupe !== null} onClick={() => importer([o], 'creer' + o)}>{occupe === 'creer' + o ? tr("Liaison…") : tr("Créer la map dans {0}", [studioName(studioCible)])}</button>}
            <button className="btn" disabled={occupe !== null} onClick={() => ignorer(o)}>{tr("Ignorer")}</button>
          </div>
        })}
      </div>}
      {projets.length === 0 && <p className="small muted" style={{ margin: 0 }}>{tr("Aucun projet UEFN trouvé sur ce PC. Ouvrez votre projet dans UEFN, puis « Actualiser », ou reliez une map avec « Parcourir… ».")}</p>}
      {msg && <p className="small" style={{ margin: 0, color: msg.ok ? 'var(--text)' : 'var(--red)' }}>{msg.texte}</p>}
    </section>

    {app.map && <EnCeMoment mapId={app.map.id} />}
  </div>
}

/** Où en est le créateur (#445), dans cet ordre : sans Pro, Forge n'est que le relais ; UEFN fermé (ou aucun projet
 * relié ouvert) ; map ouverte sans aucune tâche (concept à poser) ; tâches restant à faire (développement) ; toutes les
 * tâches faites (prête à publier). */
export type ContexteForge = 'relais' | 'ferme' | 'concept' | 'dev' | 'prete'
export function contexteForge(c: { pro: boolean; mapOuverte: boolean; total: number; restantes: number }): ContexteForge {
  if (!c.pro) return 'relais'
  if (!c.mapOuverte) return 'ferme'
  if (c.total === 0) return 'concept'
  return c.restantes > 0 ? 'dev' : 'prete'
}

type Action = { titre: string; texte: string; Icon: any; faire: () => void; off?: string }

/** Trois gros boutons en haut de l'Accueil (#445) : quoi faire maintenant, selon le contexte. Ils mènent à ce qui existe
 * déjà : ouvrir UEFN (#402), les écrans de Forge, la tâche conseillée par POP lancée avec son IA (#420), le site. */
function ActionsContexte({ pro, etat, ouvert, projetsLus, maps, projetDe, ouvrirUefn, occupe, aller, prendre, mapId, versMaps: versMapsVue }: {
  pro: boolean; etat: string; ouvert: string | null; projetsLus: boolean; maps: { id: number; nom: string; studio: string }[]
  projetDe: (nom: string) => string | undefined; ouvrirUefn: (mapId: number, projet: string) => void; occupe: string | null
  aller: (s: Section) => void; prendre: (n: number) => void
  /** Accueil d'une map (#537) : les boutons ne parlent que de cette map. */
  mapId?: number
  /** « Ouvrir une map » : par défaut, la liste des maps plus bas ; dans l'Accueil d'une map, le choix du projet. */
  versMaps?: () => void
}) {
  const app = useApp()
  const demarrage = useDemarrageUefn(etat)
  const reliees = maps.filter(m => projetDe(m.nom))
  const choisie = mapId ? reliees.find(m => m.id === mapId) : undefined
  // Map ouverte dans UEFN : celle dont le projet relié est le projet ouvert (dans l'Accueil d'une map, seulement elle).
  const ouverteMap = codeEtat(etat) === 'connecte' && ouvert
    ? (mapId ? (choisie && projetDe(choisie.nom)!.toLowerCase() === ouvert.toLowerCase() ? choisie : undefined)
      : reliees.find(m => projetDe(m.nom)!.toLowerCase() === ouvert.toLowerCase()))
    : undefined
  // Dernière map travaillée : la map choisie, sinon la map courante si elle est reliée, sinon la première reliée.
  const derniere = choisie ?? reliees.find(m => m.id === app.map?.id) ?? reliees[0]
  const cible = ouverteMap ?? derniere
  const { data: taches, reload: relireTaches } = useLoad<any[]>(ouverteMap ? `/api/maps/${ouverteMap.id}/tasks` : null, [ouverteMap?.id])
  const { data: guide, reload: relireGuide } = useLoad<any>(ouverteMap && pro ? `/api/maps/${ouverteMap.id}/guide` : null, [ouverteMap?.id, pro])
  useLive(['tasks', 'plan'], () => { relireTaches(); relireGuide() })
  const total = taches?.length ?? 0
  const restantes = (taches ?? []).filter((t: any) => t.status !== 'done').length
  const ctx = contexteForge({ pro, mapOuverte: !!ouverteMap, total, restantes })
  // Tant que le projet ouvert dans UEFN ou les tâches de sa map ne sont pas lus, on ne devine pas le contexte
  // (sinon « UEFN fermé » s'afficherait quelques secondes alors qu'UEFN est connecté).
  if (codeEtat(etat) === 'connecte' && !projetsLus) return null
  if (ouverteMap && pro && !taches) return null
  const versMaps = versMapsVue ?? (() => document.getElementById('forge-vos-maps')?.scrollIntoView({ behavior: 'smooth' }))
  const suivante = guide?.suggestions?.[0]
  const reprendre: Action = {
    titre: tr("Reprendre là où j'en étais"),
    texte: !cible ? tr("Reliez d'abord une map à son projet UEFN.") : demarrage ? tr("UEFN démarre : choisissez le projet dans UEFN, il se reliera tout seul.") : tr("Ouvre {0} dans UEFN.", [cible.nom]),
    Icon: Play, off: !cible ? tr("Aucune map reliée") : demarrage ? tr("UEFN démarre…") : undefined,
    faire: () => { if (cible) ouvrirUefn(cible.id, projetDe(cible.nom)!) },
  }
  const ouvrir: Action = { titre: tr("Ouvrir une map"), texte: tr("Choisissez une de vos maps et ouvrez-la dans UEFN."), Icon: FolderOpen, faire: versMaps }
  const creer: Action = { titre: tr("Créer une nouvelle map"), texte: tr("Dans POP, puis reliez son projet UEFN ici."), Icon: Plus, faire: () => openCreate({ kind: 'map' }) }
  const m = ouverteMap
  const actions: Action[] = ctx === 'relais' || ctx === 'ferme' ? [reprendre, ouvrir, creer]
    : ctx === 'concept' ? [
      { titre: tr("Travailler le concept"), texte: tr("Répondez aux questions de POP sur {0} avec votre IA.", [m!.nom]), Icon: Lightbulb, faire: () => ouvrirPOP(`/map/${m!.id}`) },
      { titre: tr("Planifier la map"), texte: tr("Étapes, tâches et jalons jusqu'à la sortie."), Icon: CalendarDays, faire: () => ouvrirPOP(`/map/${m!.id}/planifier`) },
      { titre: tr("Voir le plan 2D"), texte: tr("Le niveau étage par étage, à l'échelle."), Icon: Grid3x3, faire: () => aller('plan') },
    ]
    : ctx === 'dev' ? [
      { titre: tr("Prendre la prochaine tâche"), texte: suivante ? `#${suivante.number} ${suivante.title}` : tr("Toutes les tâches sont prises : voyez l'avancement."), Icon: Play, off: suivante ? undefined : tr("Rien à prendre"), faire: () => { if (suivante) prendre(suivante.number) } },
      { titre: tr("Tester la map"), texte: tr("Vérifications et scénarios de test dans UEFN."), Icon: ClipboardCheck, faire: () => aller('verifier') },
      { titre: tr("Voir l'avancement"), texte: guide?.pace ? tr("{0} : {1} tâche(s) à finir.", [guide.pace.title, guide.pace.remaining]) : tr("{0} tâche(s) à finir sur {1}.", [restantes, total]), Icon: ListChecks, faire: () => ouvrirPOP(`/map/${m!.id}/taches`) },
    ]
    : [
      { titre: tr("Préparer la publication"), texte: tr("Toutes les tâches sont faites : « Prête à publier ? »."), Icon: Rocket, faire: () => aller('verifier') },
      { titre: tr("Lancer un test à plusieurs"), texte: tr("Scénarios de test joués par des playtesteurs."), Icon: Users, faire: () => aller('verifier') },
      { titre: tr("Voir les nouveautés à faire"), texte: tr("Prochaine mise à jour : planifiez la suite."), Icon: CalendarDays, faire: () => ouvrirPOP(`/map/${m!.id}/planifier`) },
    ]
  return <section aria-label={tr("Que faire maintenant")} className="stack" style={{ gap: 10 }}>
    <h2 className="forge-h2" style={{ margin: 0 }}>{m && ctx !== 'relais' ? tr("Que faire maintenant sur {0}", [m.nom]) : tr("Que faire maintenant")}</h2>
    <div className="forge-cta" data-contexte={ctx}>
      {actions.map(a => <button key={a.titre} className="forge-cta-carte" disabled={!!a.off || occupe !== null} title={a.off} onClick={a.faire}>
        <a.Icon size={26} strokeWidth={1.5} aria-hidden="true" />
        <span className="forge-cta-titre">{a.titre}</span>
        <span className="forge-cta-texte small muted">{a.texte}</span>
      </button>)}
    </div>
  </section>
}

/** Écran d'ouverture de Forge (#537) : une seule question, plein écran, sans tableau de bord derrière. */
function Ouverture({ invoke, liaison, choisir, gerer }: {
  invoke: Invoke; liaison: Liaison; choisir: (mapId: number, nom: string) => void; gerer: () => void
}) {
  const app = useApp()
  const [etape, setEtape] = useState<'choix' | 'projets' | 'creer'>('choix')
  const [nom, setNom] = useState('')
  const admins = (app.me?.studios ?? []).filter(s => ['admin', 'owner'].includes(s.role))
  const [studio, setStudio] = useState<number | null>(null)
  const [cree, setCree] = useState<{ id: number; nom: string } | null>(null)
  const [erreur, setErreur] = useState('')
  const liens = liaison && memeServeur(liaison.serveur, location.origin) ? liaison.liens ?? [] : []
  const relie = (n: string) => liens.some(l => l.map.toLowerCase() === n.toLowerCase())
  // La dernière map travaillée en premier, puis les maps reliées, puis les autres.
  const maps = (app.me?.studios ?? []).filter(s => ['member', 'admin', 'owner'].includes(s.role))
    .flatMap(s => s.maps.map(m => ({ id: m.id, nom: m.name, studio: studioName(s) })))
    .sort((a, b) => Number(b.id === app.map?.id) - Number(a.id === app.map?.id) || Number(relie(b.nom)) - Number(relie(a.nom)) || a.nom.localeCompare(b.nom))
  const prenom = (app.me?.user.name ?? '').split(' ')[0]
  const creer = async (e: React.FormEvent) => {
    e.preventDefault(); setErreur('')
    const sid = studio ?? admins[0]?.id
    if (!sid || !nom.trim()) return
    try {
      const r = await api.post<{ map_id: number }>(`/api/studios/${sid}/maps`, { name: nom.trim() })
      await app.reload(); setCree({ id: r.map_id, nom: nom.trim() })
    } catch (er: any) { setErreur(er.message) }
  }
  const carte = (titre: string, texte: string, Icon: any, faire: () => void, premier?: boolean) =>
    <button className={'forge-cta-carte' + (premier ? '' : ' secondaire')} onClick={faire}>
      <Icon size={30} strokeWidth={1.5} aria-hidden="true" />
      <span className="forge-cta-titre">{titre}</span>
      <span className="forge-cta-texte small muted">{texte}</span>
    </button>
  return <main className="forge-ouverture" aria-label={tr("Que voulez-vous faire ?")}>
    <img src="/logo.png" alt="POP" style={{ height: 52, filter: app.dark ? 'none' : 'invert(1)' }} />
    {etape === 'choix' && <>
      <h1 className="forge-h1" style={{ margin: 0, textAlign: 'center' }}>{tr("Bonjour {0}, que voulez-vous faire ?", [prenom])}</h1>
      <div className="forge-cta">
        {carte(tr("Choisir un projet"), maps.length ? tr("Reprendre une de vos {0} maps.", [maps.length]) : tr("Aucune map pour l'instant."), FolderOpen, () => setEtape('projets'), true)}
        {carte(tr("Créer un nouveau projet"), tr("Une nouvelle map dans POP, reliée à UEFN."), Plus, () => setEtape('creer'))}
        {carte(tr("Gérer mes maps et mon studio"), tr("Le tableau de bord complet de Forge."), Building2, gerer)}
      </div>
      <MajForge invoke={invoke} />
    </>}
    {etape === 'projets' && <section className="forge-ouverture-liste stack" style={{ gap: 8 }}>
      <h1 className="forge-h1" style={{ margin: 0 }}>{tr("Choisir un projet")}</h1>
      {maps.length === 0 && <p className="muted">{tr("Aucune map pour l'instant : créez-en une.")}</p>}
      {maps.map(m => <button key={m.id} className="forge-map-ligne forge-ouverture-map" onClick={() => choisir(m.id, m.nom)}>
        <span style={{ flex: 1, minWidth: 0, display: 'flex', flexDirection: 'column', alignItems: 'flex-start' }}>
          <span>{m.nom}{m.id === app.map?.id && <span className="small muted"> · {tr("dernière travaillée")}</span>}</span>
          <span className="small muted">{m.studio} · {relie(m.nom) ? tr("reliée à UEFN") : tr("pas encore reliée à UEFN")}</span>
        </span>
        <span aria-hidden="true">→</span>
      </button>)}
      <button className="linkbtn" style={{ alignSelf: 'flex-start' }} onClick={() => setEtape('choix')}>← {tr("Retour")}</button>
    </section>}
    {etape === 'creer' && <section className="forge-ouverture-liste stack" style={{ gap: 12 }}>
      <h1 className="forge-h1" style={{ margin: 0 }}>{tr("Créer un nouveau projet")}</h1>
      {cree ? <>
        <p style={{ margin: 0 }}>{tr("La map « {0} » est créée dans POP. Dans UEFN, créez un projet nommé « {0} » : Forge le reliera tout seul.", [cree.nom])}</p>
        <button className="btn pri" style={{ alignSelf: 'flex-start' }} onClick={() => choisir(cree.id, cree.nom)}>{tr("Continuer sur {0}", [cree.nom])}</button>
      </> : admins.length === 0 ? <p className="muted">{tr("Il faut être admin d'un studio pour y créer une map. Demandez à un admin, ou créez-la dans votre espace sur le site.")}</p> : <form className="stack" style={{ gap: 10 }} onSubmit={creer}>
        <label className="stack" style={{ gap: 4 }}><span className="small muted">{tr("Nom de la map (le même que le projet UEFN)")}</span>
          <input className="field" autoFocus value={nom} onChange={e => setNom(e.target.value)} maxLength={60} placeholder="GrassCutter" /></label>
        {admins.length > 1 && <label className="stack" style={{ gap: 4 }}><span className="small muted">{tr("Studio")}</span>
          <select className="field" value={studio ?? admins[0].id} onChange={e => setStudio(Number(e.target.value))}>{admins.map(s => <option key={s.id} value={s.id}>{studioName(s)}</option>)}</select></label>}
        {erreur && <p className="small" style={{ color: 'var(--red)', margin: 0 }}>{erreur}</p>}
        <button className="btn pri" style={{ alignSelf: 'flex-start' }} disabled={!nom.trim()}>{tr("Créer la map")}</button>
      </form>}
      <button className="linkbtn" style={{ alignSelf: 'flex-start' }} onClick={() => { setEtape('choix'); setCree(null) }}>← {tr("Retour")}</button>
    </section>}
  </main>
}

/** Accueil d'une map (#537, demande de benybens) : seulement la map de travail. Les trois boutons d'action (#445), sa
 * feuille de route (jalons, prochain objectif, rythme) et ses tâches en cours et à faire ; la liste de toutes les maps
 * est dans « Gérer mes maps et mon studio ». */
function AccueilMap({ invoke, etat, liaison, ouvert, projetLu, pro, aller, prendre, envoyerAIA, ouvrirPage, changer, gerer }: {
  invoke: Invoke; etat: string; liaison: Liaison; ouvert: string | null; projetLu: boolean; pro: boolean
  aller: (s: Section) => void; prendre: (n: number) => void; envoyerAIA: (titre: string, consigne: string) => void; ouvrirPage: (id: number | null) => void; changer: () => void; gerer: () => void
}) {
  const app = useApp()
  const m = app.map!
  const [occupe, setOccupe] = useState<string | null>(null)
  const studios = (app.me?.studios ?? []).filter(s => ['member', 'admin', 'owner'].includes(s.role))
  const maps = studios.flatMap(s => s.maps.map(x => ({ id: x.id, nom: x.name, studio: studioName(s) })))
  const liens = liaison && memeServeur(liaison.serveur, location.origin) ? liaison.liens ?? [] : []
  const projetDe = (nom: string) => liens.find(l => l.map.toLowerCase() === nom.toLowerCase())?.projet
  const ouvrirUefn = async (_: number, projet: string) => {
    setOccupe('uefn')
    try { app.toast(await lancerUefn(invoke, projet)) } catch (e: any) { app.toast(String(e?.message ?? e), true) } finally { setOccupe(null) }
  }
  const { data: vue, reload } = useLoad<any>(`/api/maps/${m.id}/overview`, [m.id])
  const { data: taches, reload: relireTaches } = useLoad<any[]>(`/api/maps/${m.id}/tasks`, [m.id])
  const { data: guide, reload: relireGuide } = useLoad<any>(pro ? `/api/maps/${m.id}/guide` : null, [m.id, pro])
  useLive(['tasks', 'plan'], () => { reload(); relireTaches(); relireGuide() })
  const aujourdhui = new Date().toISOString().slice(0, 10)
  const jalons: any[] = vue?.milestones ?? []
  const prochain = jalons.find(j => j.date >= aujourdhui)
  const enCours = (taches ?? []).filter((t: any) => t.status === 'doing' || t.status === 'blocked')
  const aFaire = (taches ?? []).filter((t: any) => t.status === 'todo')
  const studioDe = maps.find(x => x.id === m.id)?.studio
  const ligneTache = (t: any) => <div key={t.id} className="li">
    <span aria-hidden="true" className="forge-point" style={{ background: t.status === 'blocked' ? 'var(--red)' : t.status === 'doing' ? 'var(--tg)' : 'var(--text3)' }} />
    <span style={{ flex: 1, minWidth: 0, display: 'flex', flexDirection: 'column', lineHeight: 1.35 }}>
      <span>#{t.number} {t.title}</span>
      <span className="small muted">{t.status === 'doing' ? tr("En cours") : t.status === 'blocked' ? tr("Bloquée") : tr("À faire")}{t.assignee_name ? ' · ' + t.assignee_name : ''}</span>
    </span>
    {pro && t.status === 'todo' && <button className="btn" onClick={() => prendre(t.number)}>{tr("Prendre")}</button>}
  </div>
  return <div className="stack" style={{ gap: 30 }}>
    <div className="row" style={{ justifyContent: 'space-between', flexWrap: 'wrap', gap: 10 }}>
      <div style={{ display: 'flex', flexDirection: 'column' }}>
        <h1 className="forge-h1" style={{ margin: 0 }}>{m.name}</h1>
        {studioDe && <span className="small muted">{studioDe}</span>}
      </div>
      <div className="row" style={{ gap: 8 }}>
        <BoutonRetour mapId={m.id} forge className="btn pri" envoyer={envoyerAIA} />
        <button className="btn" onClick={changer}>{tr("Changer de projet")}</button>
        <button className="btn" onClick={gerer}>{tr("Gérer mes maps et mon studio")}</button>
      </div>
    </div>
    <ActionsContexte pro={pro} etat={etat} ouvert={ouvert} projetsLus={projetLu} maps={maps} projetDe={projetDe} ouvrirUefn={ouvrirUefn} occupe={occupe} aller={aller} prendre={prendre} mapId={m.id} versMaps={changer} />
    <section className="stack" style={{ gap: 10 }} aria-label={tr("Feuille de route")}>
      <h2 className="forge-h2" style={{ margin: 0 }}>{tr("Feuille de route")}</h2>
      {guide?.pace && <p className="small" style={{ margin: 0, color: guide.pace.on_track ? 'var(--text2)' : 'var(--red)' }}>{guide.pace.on_track
        ? tr("Objectif « {0} » le {1} : {2} tâche(s) à finir, dans les temps.", [guide.pace.title, guide.pace.date, guide.pace.remaining])
        : tr("Objectif « {0} » le {1} : {2} tâche(s) à finir, en retard sur le rythme actuel.", [guide.pace.title, guide.pace.date, guide.pace.remaining])}</p>}
      {!vue ? <p className="small muted" style={{ margin: 0 }}>{tr("Chargement…")}</p> : jalons.length === 0 ? <p className="small muted" style={{ margin: 0 }}>{tr("Aucun jalon : planifiez la map pour avoir une feuille de route.")}</p>
        : <div className="forge-jalons">{jalons.map(j => <div key={j.id} className={'forge-jalon' + (j === prochain ? ' prochain' : j.date < aujourdhui ? ' passe' : '')}>
          <span className="small muted">{j.date}</span><span>{j.title}</span>
        </div>)}</div>}
      {vue?.tiles && <p className="small muted" style={{ margin: 0 }}>{tr("{0} tâche(s) faite(s) sur {1}.", [vue.tiles.done, vue.tiles.total])}</p>}
    </section>
    <section className="stack" style={{ gap: 6 }} aria-label={tr("Tâches")}>
      <div className="row" style={{ justifyContent: 'space-between' }}>
        <h2 className="forge-h2" style={{ margin: 0 }}>{tr("Tâches en cours et à faire")}</h2>
        <button className="linkbtn" onClick={() => ouvrirPOP(`/map/${m.id}/taches`)}>{tr("Toutes les tâches")}</button>
      </div>
      {!taches ? <p className="small muted" style={{ margin: 0 }}>{tr("Chargement…")}</p> : enCours.length + aFaire.length === 0 ? <p className="small muted" style={{ margin: 0 }}>{tr("Aucune tâche en cours ni à faire.")}</p>
        : <>{enCours.map(ligneTache)}{aFaire.slice(0, Math.max(0, 8 - enCours.length)).map(ligneTache)}</>}
    </section>
    <DocAccueil mapId={m.id} ouvrir={ouvrirPage} />
    <EnCeMoment mapId={m.id} />
  </div>
}

/** Accueil d'une map (#588) : accès à la documentation et ses dernières pages modifiées. */
function DocAccueil({ mapId, ouvrir }: { mapId: number; ouvrir: (id: number | null) => void }) {
  const { data: pages, reload } = useLoad<any[]>(`/api/maps/${mapId}/pages`, [mapId])
  useLive(['pages'], reload)
  const recentes = [...(pages ?? [])].sort((a, b) => String(b.updated_at ?? '').localeCompare(String(a.updated_at ?? ''))).slice(0, 4)
  return <section className="stack" style={{ gap: 6 }} aria-label={tr("Documentation")}>
    <div className="row" style={{ justifyContent: 'space-between' }}>
      <h2 className="forge-h2" style={{ margin: 0 }}>{tr("Documentation")}</h2>
      <button className="linkbtn" onClick={() => ouvrir(null)}>{tr("Toute la documentation")}</button>
    </div>
    {!pages ? <p className="small muted" style={{ margin: 0 }}>{tr("Chargement…")}</p> : !recentes.length ? <p className="small muted" style={{ margin: 0 }}>{tr("Aucune page pour l'instant : concept, règles, notes… tout s'écrit dans la documentation.")}</p>
      : recentes.map(p => <button key={p.id} className="li" style={{ width: '100%', textAlign: 'left', background: 'none', border: 0, cursor: 'pointer' }} onClick={() => ouvrir(p.id)}>
        <FileText size={16} strokeWidth={1.5} aria-hidden="true" />
        <span style={{ flex: 1, minWidth: 0 }}>{p.title || tr("Sans titre")}</span>
        {p.updated_at && <span className="small muted">{ago(p.updated_at)}</span>}
      </button>)}
  </section>
}

/** Les agents de la map et leur tâche (registre #93), avec « Voir dans POP » sur chaque tâche. */
function EnCeMoment({ mapId }: { mapId: number }) {
  const { data, reload } = useLoad<any[]>(`/api/maps/${mapId}/agents`, [mapId])
  // Résumés en français fabriqués par POP à partir du journal MCP (#321) : équipe, agents, tâches terminées.
  const { data: res, reload: relireRes } = useLoad<any>(`/api/maps/${mapId}/resumes`, [mapId])
  useLive(['agents', 'tasks', 'fil'], () => { reload(); relireRes() })
  if (!data) return null
  const phraseDe = (id: number) => txPhrase(res?.agents?.find((x: any) => x.id === id)?.phrase)
  return <section>
    <h2 className="forge-h2">{tr("En ce moment")}</h2>
    {res?.equipe?.phrase && <p style={{ margin: '0 0 8px' }}>{txPhrase(res.equipe.phrase)}</p>}
    {data.length === 0 && <p className="muted" style={{ margin: 0 }}>{tr("Aucune IA ne travaille sur cette map.")}</p>}
    {data.map(a => <div key={a.id} className="li">
      <span aria-hidden="true" style={{ width: 8, height: 8, borderRadius: '50%', background: a.task ? 'var(--tg)' : 'var(--text3)' }} />
      <span style={{ flex: 1, minWidth: 0, display: 'flex', flexDirection: 'column', lineHeight: 1.35 }}>
        <span>{a.task ? `#${a.task.number} ${a.task.title}` : tr("Pas de tâche réservée")}</span>
        <span className="small muted">{a.name}{phraseDe(a.id) ? ' · ' + phraseDe(a.id) : a.last_action ? ' · ' + txAction(a.last_action) : ''}</span>
      </span>
      {a.task && <button className="linkbtn" onClick={() => ouvrirPOP(`/map/${mapId}/taches?q=%23${a.task.number}`)}>{tr("Voir dans POP")}</button>}
    </div>)}
    {(res?.taches ?? []).slice(0, 3).map((x: any) => <div key={x.number} className="li">
      <span aria-hidden="true" style={{ width: 8, height: 8, borderRadius: '50%', background: 'var(--text3)' }} />
      <span style={{ flex: 1, minWidth: 0, display: 'flex', flexDirection: 'column', lineHeight: 1.35 }}>
        <span>#{x.number} {x.title}</span>
        <span className="small muted">{x.par ? x.par + ' · ' : ''}{txPhrase(x.phrase)}</span>
      </span>
    </div>)}
  </section>
}

/** Écrans de construction réservés à l'abonnement Pro, essai compris (#102). Sans Pro, Forge reste le relais UEFN
 * (#404) ; l'écran se débloque sans redémarrer dès que l'abonnement est actif. */
function ForgePro() {
  const app = useApp()
  useEffect(() => { const t = setInterval(() => app.reload(), 10000); return () => clearInterval(t) }, [])
  // Présentation du site (#516, #523) : prix par jour, Mensuel / Annuel seulement si l'annuel existe, réassurance.
  const { data: b } = useLoad<any>('/api/billing')
  const [an, setAn] = useState(false)
  const annuel = an && !!b?.annual
  return <div className="card" style={{ maxWidth: 560, padding: 28, margin: '0 auto' }}>
    <h1 className="forge-h1">{tr("Inclus dans l’abonnement Pro")}</h1>
    <p className="muted">{tr("Les agents, les vérifications, la bibliothèque et les outils de Forge construisent votre map dans UEFN avec vos IA. Ils sont inclus dans l’abonnement Pro, essai gratuit compris. Sans Pro, Forge reste votre relais UEFN : il relie vos projets et pilote UEFN pour le site et vos IA connectées.")}</p>
    {b?.prices?.pro && <div className="stack" style={{ gap: 10, margin: '6px 0 14px' }}>
      {b.annual && <div className="bfreq" role="group" aria-label={tr("Fréquence de facturation")}>
        <button type="button" className={!an ? 'on' : ''} aria-pressed={!an} onClick={() => setAn(false)}>{tr("Mensuel")}</button>
        <button type="button" className={an ? 'on' : ''} aria-pressed={an} onClick={() => setAn(true)}>{tr("Annuel")}<em>{tr("2 mois offerts")}</em></button>
      </div>}
      <div className="bprice">{annuel ? b.prices_year?.pro : b.prices.pro}<span>{annuel ? tr("/ an") : tr("/ mois")}</span></div>
      <div className="bjour">{annuel ? tr("Soit 2 mois offerts sur l’année") : tr("Moins d’1 € par jour")}</div>
      <div className="bsure"><span><Check size={14} />{tr("Annulable à tout moment, en un clic")}</span><span><ShieldCheck size={14} />{tr("Paiement sécurisé par Stripe")}</span></div>
    </div>}
    <div className="forge-ligne">
      <button className="btn pri" onClick={() => ouvrirSite('/parametres')}>{tr("Voir l’abonnement Pro")}</button>
      <button className="btn" onClick={() => app.reload()}>{tr("J’ai changé d’abonnement")}</button>
    </div>
    <p className="small muted" style={{ marginBottom: 0 }}>{tr("Ces écrans se débloquent tout seuls dès que l’abonnement est actif.")}</p>
  </div>
}

/** Relais sur une ancienne adresse de POP (#602) : ses liaisons ne joignent pas POP (le serveur refuse l'adresse) et
 * l'Accueil les cache. Un clic lui donne l'adresse de Forge, sans perdre les liaisons ni leurs jetons. */
function AdresseRelais({ invoke, liaison, relire }: { invoke: Invoke; liaison: Liaison; relire: () => void }) {
  const app = useApp()
  const [occupe, setOccupe] = useState(false)
  const [erreur, setErreur] = useState('')
  if (!liaison?.serveur || !(liaison.liens?.length) || memeServeur(liaison.serveur, location.origin)) return null
  const corriger = async () => {
    setOccupe(true); setErreur('')
    try { app.toast(tr(await invoke<string>('corriger_adresse_relais'))); relire() }
    // Forge d'avant #602 : la commande n'existe pas, la mise à jour de Forge la donne.
    catch (e: any) { setErreur(String(e?.message ?? e).includes('not allowed') || String(e).includes('not found') ? tr("Mettez d’abord Forge à jour, puis réessayez.") : String(e?.message ?? e)) }
    finally { setOccupe(false) }
  }
  return <div className="warn" role="alert" style={{ marginBottom: 18, flexWrap: 'wrap' }}>
    <AlertTriangle size={18} strokeWidth={1.5} />
    <span style={{ flex: 1 }}>{tr("Le relais utilise une ancienne adresse de POP ({0}) : vos projets reliés ne joignent pas POP.", [liaison.serveur])}{erreur && <span className="err small" style={{ display: 'block' }}>{erreur}</span>}</span>
    <button className="btn pri" disabled={occupe} onClick={corriger}>{occupe ? tr("Correction…") : tr("Utiliser {0}", [location.origin])}</button>
  </div>
}

/** Mise à jour de Forge (#79) : vérifiée au lancement puis toutes les 6 h ; installée en un clic, signature vérifiée
 * par Forge. Une Forge d'avant #79 n'a pas la commande : rien ne s'affiche. */
function MajForge({ invoke }: { invoke: Invoke }) {
  const [maj, setMaj] = useState<{ version: string; notes?: string } | null>(null)
  const [plusTard, setPlusTard] = useState(false)
  const [occupe, setOccupe] = useState(false)
  const [erreur, setErreur] = useState('')
  useEffect(() => {
    const verifier = () => invoke<{ version: string; notes?: string } | null>('maj_verifier').then(setMaj).catch(() => {})
    verifier(); const t = setInterval(verifier, 6 * 3600 * 1000)
    // « Vérifier les mises à jour » des Réglages (#437).
    const f = (e: Event) => { setMaj((e as CustomEvent).detail); setPlusTard(false) }
    window.addEventListener('pop-forge-maj', f)
    return () => { clearInterval(t); window.removeEventListener('pop-forge-maj', f) }
  }, [invoke])
  if (!maj || plusTard) return null
  const installer = async () => {
    setOccupe(true); setErreur('')
    try { await invoke('maj_installer') } catch (e: any) { setErreur(String(e)); setOccupe(false) }
  }
  return <div className="warn" role="status" style={{ marginBottom: 18, flexWrap: 'wrap' }}>
    <RefreshCw size={18} strokeWidth={1.5} />
    <span style={{ flex: 1 }}>{tr("Nouvelle version de Forge : {0}. Elle s’installe en un clic, puis Forge redémarre.", [maj.version])}{maj.notes && maj.notes !== 'Nouvelle version de POP Forge.' && <span className="small" style={{ display: 'block', whiteSpace: 'pre-line', marginTop: 4 }}>{maj.notes}</span>}{erreur && <span className="err small" style={{ display: 'block' }}>{erreur}</span>}</span>
    <button className="btn pri" disabled={occupe} onClick={installer}>{occupe ? tr("Mise à jour…") : tr("Mettre à jour")}</button>
    {!occupe && <button className="btn" onClick={() => setPlusTard(true)}>{tr("Plus tard")}</button>}
  </div>
}

/** États et dépannage (#300) : chaque problème de la map avec son action et l'aide en un clic. */
function Bandeau({ mapId, etat, aller, invoke, projet, ailleurs }: { mapId: number; etat: string; aller: (s: any) => void; invoke: Invoke; projet?: string; ailleurs?: { nom: string; mapId: number | null } | null }) {
  const app = useApp()
  const [lancement, setLancement] = useState<string | null>(null)
  // « Ouvrir UEFN » (#445, retour de benybens) : UEFN fermé → Forge le lance sur le projet relié de la map (#402).
  const ouvrirUefn = async () => {
    if (!projet) return
    setLancement(tr("Ouverture…"))
    try { setLancement(await lancerUefn(invoke, projet)) } catch (e: any) { setLancement(String(e?.message ?? e)) }
  }
  const demarrage = useDemarrageUefn(etat)
  const { data, reload } = useLoad<any>(`/api/maps/${mapId}/diagnostic`, [mapId, etat])
  const [aide, setAide] = useState<string | null>(null)
  useEffect(() => app.subscribe(m => { if (m?.t === 'uefn' || m?.t === 'agent' || m?.t === 'relay') reload() }), [mapId])
  useEffect(() => { const t = setInterval(reload, 30000); return () => clearInterval(t) }, [mapId])
  const pbs: any[] = data?.problems ?? []
  if (!pbs.length) return null
  const agir = (p: any) => {
    if (p.action === 'accueil') aller('accueil')
    else if (p.action === 'verifier' || p.action === 'construire') aller('verifier')
    else if (p.action === 'agents') aller('agents')
    else if (p.action === 'reessayer') reload()
    else setAide(aide === p.code ? null : p.code)
  }
  return <div className="stack" style={{ gap: 8, marginBottom: 22 }} role="status" aria-label={tr("État de Forge")}>
    {pbs.map((p, i) => <div key={i} className="card" style={{ padding: '10px 14px', borderColor: 'var(--red)' }}>
      <div className="forge-ligne">
        <span className="forge-point" style={{ background: 'var(--red)' }} aria-hidden="true" />
        {/* UEFN ouvert sur une autre map (#538) : on le dit au lieu de « fermé », et on propose de passer à cette map. */}
        <span style={{ flex: 1 }}>{p.code === 'mcp-arrete' && ailleurs && projet ? tr("UEFN est ouvert sur {0}, pas sur {1}.", [ailleurs.nom, nomDossier(projet)])
          : p.code === 'agent-muet' && p.agent ? tr("{0} ne répond plus depuis plus de 30 min (tâche #{1}).", [nomAgent(p.agent.owner, p.agent.id), p.agent.task])
          : tr(p.title)}</span>
        {/* Agent parti sans libérer sa tâche (#670) : on la libère d'ici, avec une note de reprise. */}
        {p.code === 'agent-muet' && p.agent && <button className="btn pri" onClick={() => api.post(`/api/maps/${mapId}/agents/${p.agent.id}/release`, {}).then(() => { app.toast(tr("Tâche #{0} libérée", [p.agent.task])); reload() }).catch((e: any) => app.toast(e.message, true))}>{tr("Libérer la tâche")}</button>}
        {p.code === 'mcp-arrete' && ailleurs?.mapId && <button className="btn pri" onClick={() => app.setMapId(ailleurs.mapId!)}>{tr("Passer à {0}", [ailleurs.nom])}</button>}
        {p.code === 'mcp-arrete' && projet && !ailleurs && <button className="btn pri" disabled={lancement === tr("Ouverture…") || demarrage} onClick={ouvrirUefn}>{demarrage ? tr("UEFN démarre…") : tr("Ouvrir UEFN")}</button>}
        <button className="btn" onClick={() => agir(p)}>{tr(p.label)}</button>
        <button className="linkbtn" onClick={() => setAide(aide === p.code + i ? null : p.code + i)}>{tr("Pourquoi ?")}</button>
      </div>
      {p.code === 'mcp-arrete' && lancement && <p className="small" style={{ margin: '8px 0 0' }}>{lancement}</p>}
      {(aide === p.code + i || aide === p.code) && <p className="small" style={{ margin: '8px 0 0' }}>{tr(p.help)}</p>}
    </div>)}
  </div>
}

/** Page de téléchargement de POP Forge (#80), quand /forge s'ouvre dans un navigateur. */
function Telecharger() {
  const app = useApp()
  const navigate = useNavigate()
  const [info, setInfo] = useState<any>(null)
  const [refus, setRefus] = useState('')
  useEffect(() => { api.get('/api/forge/download').then(setInfo).catch((e: any) => setRefus(e.message)) }, [])
  return <div className={'app' + (app.dark ? ' dark' : '')}>
    <div className="main" style={{ margin: 12, padding: 32, overflow: 'auto' }}>
      <div className="stack" style={{ maxWidth: 680, margin: '0 auto', gap: 18 }}>
        <h1 style={{ margin: 0, fontWeight: 500 }}>{tr("Télécharger POP Forge")}</h1>
        <p className="muted" style={{ margin: 0 }}>{tr("L’application Windows de POP : elle relie vos projets UEFN à POP (gratuit), et avec Pro vos IA y construisent la map pendant que vous suivez tout au même endroit.")}</p>
        <section className="card" style={{ padding: 20 }}>
          {refus ? <p style={{ margin: 0 }}>{refus}</p> : !info ? <p className="muted" style={{ margin: 0 }}>{tr("Chargement…")}</p> : !info.available ? <p style={{ margin: 0 }}>{tr("Aucune version publiée pour l’instant : revenez bientôt.")}</p> : <>
            <div className="forge-ligne" style={{ justifyContent: 'space-between' }}>
              <div><b>{tr("POP Forge {0}", [info.version ?? ''])}</b><div className="small muted">{tr("Windows 10 ou 11, 64 bits · {0} Mo · publiée le {1}", [Math.max(1, Math.round(info.size / 1e6)), info.date ?? '—'])}</div></div>
              <a className="btn pri" href={info.url} download>{tr("Télécharger l’installateur")}</a>
            </div>
          </>}
        </section>
        <section className="card" style={{ padding: 20 }}>
          <h2 style={{ marginTop: 0, fontSize: 17, fontWeight: 500 }}>{tr("Configuration requise")}</h2>
          <ul style={{ margin: 0, paddingLeft: 18, lineHeight: 1.7 }}>
            <li>{tr("Windows 10 ou 11, 64 bits.")}</li>
            <li>{tr("Unreal Editor for Fortnite (UEFN) installé, avec son serveur MCP pour piloter le projet.")}</li>
            <li>{tr("Un compte POP : Forge est gratuit comme relais UEFN ; ses agents, vérifications, bibliothèque et outils sont inclus dans l’abonnement Pro (essai gratuit compris).")}</li>
          </ul>
        </section>
        <section className="card" style={{ padding: 20 }}>
          <h2 style={{ marginTop: 0, fontSize: 17, fontWeight: 500 }}>{tr("Si Windows affiche « Windows a protégé votre ordinateur »")}</h2>
          <p style={{ marginTop: 0 }}>{tr("Pendant la bêta, l’installateur n’est pas encore signé : Windows SmartScreen le signale comme une application inconnue. C’est normal.")}</p>
          <ol style={{ margin: 0, paddingLeft: 18, lineHeight: 1.7 }}>
            <li>{tr("Cliquez sur « Informations complémentaires ».")}</li>
            <li>{tr("Vérifiez que l’éditeur indiqué est « POP » ou « Éditeur inconnu » et que le fichier s’appelle pop-forge-setup.exe.")}</li>
            <li>{tr("Cliquez sur « Exécuter quand même », puis suivez l’installation.")}</li>
            <li>{tr("Au premier lancement, entrez l’adresse de POP : pop-uefn.com, puis connectez-vous.")}</li>
          </ol>
        </section>
        <p className="small muted" style={{ margin: 0 }}>{tr("POP Forge remplace UEFN Link (pop-link.exe) : fermez l’ancien relais avant de lancer Forge, vos projets déjà reliés sont repris.")}</p>
        <div><button className="btn" onClick={() => navigate('/')}>{tr("Retour à POP")}</button></div>
      </div>
    </div>
  </div>
}

/** Bibliothèque de Forge : modules Verse (#86) et assets (#92, #382). */
function Bibliotheque({ mapId, studioId }: { mapId: number | null; studioId: number | null }) {
  const [vue, setVue] = useState<'verse' | 'assets'>('verse')
  return <div className="stack" style={{ gap: 18 }}>
    <div className="tabs" role="tablist" aria-label={tr("Bibliothèque")}>
      <button role="tab" aria-selected={vue === 'verse'} className={vue === 'verse' ? 'on' : ''} onClick={() => setVue('verse')}>{tr("Modules Verse")}</button>
      <button role="tab" aria-selected={vue === 'assets'} className={vue === 'assets' ? 'on' : ''} onClick={() => setVue('assets')}>{tr("Assets")}</button>
    </div>
    {vue === 'verse' ? <ForgeVerse mapId={mapId} studioId={studioId} /> : <ForgeBibliotheque mapId={mapId} studioId={studioId} />}
  </div>
}

/** Photo de l'écran du jeu par Forge (#350) : PNG en base64 → Blob prêt à envoyer au stockage. */
async function captureJeu(invoke: Invoke): Promise<Blob> {
  const b64 = await invoke('capture_jeu') as string
  const bin = atob(b64)
  const o = new Uint8Array(bin.length)
  for (let i = 0; i < bin.length; i++) o[i] = bin.charCodeAt(i)
  return new Blob([o], { type: 'image/png' })
}

/** Barre latérale de Forge (#521), comme celle du site (#493, #506) : titres de catégorie en petites capitales,
 * repliables au clic ; au survol, des points ⋮⋮ à droite d'un onglet ; en les tenant, l'onglet suit la souris dans sa
 * catégorie et les autres s'écartent. Ordre et catégories repliées gardés sur le compte (ui_prefs.forge_nav). */
function NavForge({ section, site, aller, pro, badges = {} }: { section: Section | null; site: string; aller: (s: Section) => void; pro: boolean; badges?: Partial<Record<Section, number>> }) {
  const app = useApp()
  const navigate = useNavigate()
  const [p, setP] = useState<NavForge>(() => app.me?.ui_prefs?.forge_nav ?? {})
  useEffect(() => { setP(app.me?.ui_prefs?.forge_nav ?? {}) }, [app.me?.user.id])
  const garder = (n: NavForge) => {
    setP(n)
    const all = { ...(app.me?.ui_prefs ?? {}), forge_nav: n }
    if (app.me) app.me.ui_prefs = all
    api.put('/api/me/ui-prefs', all).catch(() => {})
  }
  const replie = (k: string) => (p.collapsed ?? []).includes(k)
  const plier = (k: string) => { const c = p.collapsed ?? []; garder({ ...p, collapsed: c.includes(k) ? c.filter(x => x !== k) : [...c, k] }) }
  const groupes = ranger(p)
  const [tire, setTire] = useState<string | null>(null)
  const tri = useRef<{ k: string; els: HTMLElement[]; from: number; to: number; y0: number; pas: number; z: number } | null>(null)
  const debut = (e: React.PointerEvent<HTMLElement>, k: string, s: Section) => {
    if (e.button !== 0) return
    e.preventDefault(); e.stopPropagation()
    const a = e.currentTarget.closest('a') as HTMLElement | null
    if (!a || !a.parentElement) return
    const els = [...a.parentElement.querySelectorAll<HTMLElement>(':scope > a')]
    const from = els.indexOf(a)
    const r0 = els[0].getBoundingClientRect(), r1 = els[1]?.getBoundingClientRect()
    const z = parseFloat(getComputedStyle(document.documentElement).zoom || '1') || 1
    e.currentTarget.setPointerCapture(e.pointerId)
    for (const el of els) el.style.transition = el === a ? 'none' : 'transform .18s ease'
    tri.current = { k, els, from, to: from, y0: e.clientY, pas: r1 ? r1.top - r0.top : r0.height, z }
    setTire(s)
  }
  const bouge = (e: React.PointerEvent<HTMLElement>) => {
    const t = tri.current
    if (!t) return
    const n = t.els.length
    const dy = Math.max(-t.from * t.pas, Math.min((n - 1 - t.from) * t.pas, e.clientY - t.y0))
    t.to = Math.max(0, Math.min(n - 1, t.from + Math.round(dy / t.pas)))
    t.els.forEach((el, i) => {
      const d = i === t.from ? dy : t.from < t.to && i > t.from && i <= t.to ? -t.pas : t.to < t.from && i >= t.to && i < t.from ? t.pas : 0
      el.style.transform = d ? `translateY(${d / t.z}px)` : ''
    })
  }
  const fin = () => {
    const t = tri.current
    tri.current = null
    setTire(null)
    if (!t) return
    for (const el of t.els) { el.style.transition = 'none'; el.style.transform = '' }
    requestAnimationFrame(() => { for (const el of t.els) el.style.transition = '' })
    if (t.to === t.from) return
    const order: Record<string, string[]> = {}
    for (const [k, , items] of groupes) if (k) order[k] = [...items]
    const l = order[t.k]
    l.splice(t.to, 0, ...l.splice(t.from, 1))
    garder({ ...p, order })
  }
  // Écrans de gestion du site (#846) : mêmes catégories et même ordre que la barre du site, ouverts dans Forge ;
  // le Dashboard de la map juste sous l'Accueil. « Pages » est la Documentation de Forge.
  const groupeSite = ([k, titre, items]: [string, string, [string, string, any][]]) => { const cle = 'site-' + (k || 'tete'); return <div key={cle} className="nav">
    {titre && <button type="button" className="navsec navsec-btn lbl" aria-expanded={!replie(cle)} onClick={() => plier(cle)}>{titre}{k === 'analyse' && !app.me?.analyse && <Lock size={12} className="nav-lock" />}<ChevronDown size={14} className={'navsec-chev' + (replie(cle) ? ' off' : '')} /></button>}
    {!replie(cle) && items.map(([p, label, Icon]) => {
      const doc = p.endsWith('/pages')
      const on = doc ? section === 'documentation' || site.startsWith(p) : site === p || (!/^\/map\/\d+$/.test(p) && site.startsWith(p + '/'))
      return <a key={p} href={'/forge' + p} className={on ? 'on' : ''} aria-current={on ? 'page' : undefined} onClick={e => { e.preventDefault(); if (doc) aller('documentation'); else navigate('/forge' + p) }}>
        <Icon size={20} strokeWidth={1.5} /><span className="lbl">{label}</span>
      </a>
    })}
  </div> }
  const site_ = navSite(app)
  return <nav className="nav" aria-label="Forge">
    {groupes.map(([k, titre, items]) => [<div key={k || 'tete'} className={'nav' + (tire && k && tri.current?.k === k ? ' nav-tri' : '')}>
      {titre && <button type="button" className="navsec navsec-btn lbl" aria-expanded={!replie(k)} onClick={() => plier(k)}>{titre}<ChevronDown size={14} className={'navsec-chev' + (replie(k) ? ' off' : '')} /></button>}
      {!replie(k) && items.map(s => {
        const [, label, Icon] = SECTIONS.find(x => x[0] === s)!
        return <a key={s} href="#" draggable={false} className={(section === s ? 'on' : '') + (tire === s ? ' dragging' : '')} aria-current={section === s ? 'page' : undefined} onClick={e => { e.preventDefault(); aller(s) }}>
          <Icon size={20} strokeWidth={1.5} /><span className="lbl">{label}</span>
          {!!badges[s] && <span className="nav-badge" title={tr("{0} question(s) en attente", [badges[s]])} aria-label={tr("{0} question(s) en attente", [badges[s]])}>{badges[s]}</span>}
          {!pro && s !== 'accueil' && <span className="small" style={{ marginLeft: 'auto', color: 'rgb(163,163,163)' }}>Pro</span>}
          {k && items.length > 1 ? <span className="nav-grip" title={tr('Glisser pour déplacer dans la catégorie')} aria-hidden
            onClick={e => { e.preventDefault(); e.stopPropagation() }}
            onPointerDown={e => debut(e, k, s)} onPointerMove={bouge} onPointerUp={fin} onPointerCancel={fin}><GripVertical size={14} strokeWidth={1.75} /></span> : null}
        </a>
      })}
    </div>, ...(k ? [] : site_.filter(g => !g[0]).map(groupeSite))])}
    {site_.filter(g => g[0]).map(groupeSite)}
  </nav>
}
