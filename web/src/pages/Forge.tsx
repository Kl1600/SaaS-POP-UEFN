// POP Forge (#78) : interface de l'application de bureau, centrée sur la construction avec l'IA (maquettes validées
// par Kl1600 le 24/11). Servie par POP sur /forge et affichée dans Forge ; elle parle au relais POP Forge de Forge par
// ses commandes (projets, état, liaison). Tout le travail se fait dans Forge (décision du 30/11, #846) : les écrans de
// gestion du site s'y ouvrent sous /forge/… ; seuls le compte et l'abonnement s'ouvrent dans le navigateur.
import { deconnecter, recopierAgents } from '../session'
import { BandeauNonEnregistreMap } from '../components/NonEnregistre'
import { Fragment, useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState } from 'react'
import NOUVEAUTES from '../../../forge/NOUVEAUTES.md?raw'
import { Routes, useLocation, useNavigate } from 'react-router-dom'
import { navSite } from '../components/Layout'
import { CreateHost, openCreate } from '../components/MapSwitcher'
import { PasserForgePro, refusGratuit } from '../components/Billing'
import { ForgeMapPicker } from '../components/ForgeMapPicker'
import { siteRoutes } from '../siteRoutes'
import { TelechargerForge } from './EspaceSite'
import { AlertTriangle, Bell, Lock, Bot, Building2, CalendarDays, FileText, ChevronDown, ChevronsUpDown, ClipboardCheck, ExternalLink, FolderOpen, Grid3x3, GripVertical, History, Home, LayoutList, Pin, Pinned, Settings, Library, Lightbulb, ListChecks, Minus, Moon, Play, Plus, RefreshCw, Rocket, ShieldCheck, Square, Sun, Users, Wrench, X } from '../icons'
import LangPicker from '../components/LangPicker'
import { ForgeAgents, type Mission } from '../components/ForgeAgents'
import { ForgeMaMap } from '../components/ForgeMaMap'
import { ForgeTache } from '../components/ForgeTache'
import { ForgeConnecteIA, useAccountAI } from '../components/ConnectAI'
import { PiloteAuto } from '../components/ModeAuto'
import { ForgeEquipe } from '../components/ForgeEquipe'
import { nomAgent } from '../components/StudioScene'
import { useQuestionsIA, voirQuestion } from '../components/QuestionsIA'
import { BoutonRetour } from '../components/Retour'
import { Signalement } from '../components/Signalement'
import { CourrierAgents } from '../components/CourrierAgents'
import { ForgeOutils } from '../components/ForgeMiniature'
import { ForgeDictee, RACCOURCIS, raccourci, choisirRaccourci, type Raccourci } from '../components/ForgeDictee'
import { Selecteur } from '../components/Selecteur'
import { useApp, studioName, useLive, useLoad } from '../state'
import { ago, api } from '../api'
import { tr, tx, txPhrase, txAction } from '../i18n/t'
import { codeEtat, libelleEtat, uefnOuvert } from '../forgeEtat'
import { ForgeBibliotheque } from '../components/ForgeBibliotheque'
import { ForgeVerse } from '../components/ForgeVerse'
import { ForgeAssistant } from '../components/ForgeAssistant'
import Plan2D from './Plan2D'
import Pages, { NavPagesCtx } from './Pages'
import Board from './Board'
import { Didacticiel } from '../components/Didacticiel'
import { GuideDrawer } from '../components/Guide'
import { LeoVisage } from '../components/LeoVisage'
import { resolvePath } from '../routes'
import { cssRect } from '../zoom'
import { confirmer } from '../components/Confirmation'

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
type Section = 'accueil' | 'agents' | 'equipe' | 'documentation' | 'plan' | 'bibliotheque' | 'outils' | 'reglages' | 'tache' | 'studio' | 'docs'
/** Écran demandé par un lien de Forge : une section, ou un onglet de Lancer et suivre (anciennes Vérifications, #884). */
type Cible = Section | 'verifier' | 'tester'

const SECTIONS: [Section, string, any][] = [
  ['accueil', tr("Accueil"), Home],
  ['agents', tr("Agents"), Bot],
  ['equipe', tr("Équipe"), Users],
  ['documentation', tr("Documentation"), FileText],
  ['plan', tr("Plan 2D"), Grid3x3],
  ['bibliotheque', tr("Bibliothèque"), Library],
  ['outils', tr("Outils"), Wrench],
]
/** Catégories de la barre latérale (#521, #884) : Accueil et Dashboard en tête, puis Construire, Organiser, Publier et
 * Studio, repliables, dont on peut réordonner les onglets. Ici les écrans de Forge ; navSite() donne ceux du site, rangés
 * sous les mêmes clés. Plus d'écran « Vérifications » (#884) : il est dans Lancer et suivre (Vérification, Test). */
const GROUPES: [string, string, Section[]][] = [
  ['', '', ['accueil']],
  ['construire', tr("Construire"), ['agents', 'equipe', 'plan', 'bibliotheque', 'outils']],
]
const CATEGORIES = ['', 'construire', 'organiser', 'publier', 'studio']
/** Préférences de la barre latérale, gardées sur le compte (ui_prefs.forge_nav) : ordre par catégorie (#871), catégories
 * repliées, et depuis #944 onglets et catégories masqués, onglets épinglés et titres de section. Clés absentes = menu
 * d'origine, donc une ancienne préférence reste valable. */
type NavForge = { order?: Record<string, string[]>; collapsed?: string[]; masques?: string[]; categoriesMasquees?: string[]; epingles?: string[]; sansTitres?: boolean }
// Écrans encore vides : ce qu'ils feront et les issues qui les rempliront (critère 7 de #78).
const A_VENIR: Partial<Record<Section, [string, string]>> = {
  bibliotheque: [tr("Tout ce que le studio réutilise : modules Verse, 3D, images et sons, installés en un clic."), '#86, #92, #382'],
  outils: [tr("Assets inutilisés, ambiances lumineuses, renommer et supprimer sans risque."), tr("issues à créer après les écrans principaux")],
}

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
// Lancement d'UEFN (#812, #881) : le relais suit le processus d'UEFN et dit où il en est (`etat_lancement`, lu avec
// l'état du relais toutes les 2 s). Les boutons de lancement restent désactivés tant qu'un lancement ne peut pas
// marcher : UEFN qui démarre (une minute ou plus avant de se relier), encore ouvert, ou qui finit de se fermer.
// #1019 : un UEFN fermé par l'utilisateur (fenêtre partie, processus qui finit) est « se_ferme », plus « demarre » ;
// un client Fortnite ouvert, qui empêche UEFN de démarrer, est « fortnite ».
type Lancement = 'libre' | 'demarre' | 'ouvert' | 'se_ferme' | 'echoue' | 'fortnite'
let lancementUefn: Lancement = 'libre'
// Un lancement de Forge attend sa connexion : s'il n'aboutit pas, on le dit une fois.
let attenteLancement = false
let attenteDepuis = 0
// Garde-fou (#1019) : « UEFN démarre… » ne bloque jamais plus de 3 min, ni quand le relais ne répond plus depuis 10 s.
let demarreDepuis = 0
let luA = 0
const DEMARRAGE_MAX = 180_000
const abonnesLancement = new Set<() => void>()
const majLancement = (l: Lancement) => {
  luA = Date.now()
  if (l === lancementUefn) return
  if (l === 'demarre') demarreDepuis = Date.now()
  lancementUefn = l
  abonnesLancement.forEach(f => f())
}
/** UEFN fermé, d'après le processus suivi par le relais (#1019). */
const uefnFerme = () => ['libre', 'echoue', 'fortnite'].includes(lancementUefn)
/** Lance UEFN sur `projet` et marque son démarrage ; rend le message de Forge traduit. */
async function lancerUefn(invoke: Invoke, projet: string): Promise<string> {
  const r = await invoke<string>('ouvrir_uefn', { projet })
  attenteLancement = true
  attenteDepuis = Date.now()
  majLancement('demarre')
  demarreDepuis = Date.now()
  return tx(r)
}
/** Relie la map `mapId` au projet UEFN `projet` (#153, #1367) : code d'appairage demandé à POP, puis le relais de Forge
 *  ajoute ce projet. Rend le message de Forge traduit. */
async function relierProjet(invoke: Invoke, mapId: number, projet: string): Promise<string> {
  const { code } = await api.post<{ code: string }>(`/api/maps/${mapId}/relay/pair`)
  return tx(await invoke<string>('relier', { code, projet }))
}
const dossierNormal = (p: string) => p.replace(/\\/g, '/').replace(/\/+$/, '').toLowerCase()

/** Ce qui empêche de lancer UEFN maintenant, ou null. Rien ne bloque une fois UEFN relié. */
function useLancementUefn(etat: string): { off: string; texte: string } | null {
  const [, maj] = useState(0)
  useEffect(() => {
    const f = () => maj(n => n + 1); abonnesLancement.add(f)
    // Relecture du garde-fou : sans changement d'état, rien d'autre ne ferait revenir le bouton.
    const t = setInterval(() => { if (lancementUefn === 'demarre') f() }, 5000)
    return () => { abonnesLancement.delete(f); clearInterval(t) }
  }, [])
  if (uefnOuvert(etat)) return null
  if (lancementUefn === 'fortnite') return { off: tr("Fortnite est ouvert"), texte: tr("Fortnite est ouvert : fermez-le pour ouvrir UEFN (UEFN ne démarre pas tant que Fortnite tourne).") }
  const perdu = Date.now() - demarreDepuis > DEMARRAGE_MAX || Date.now() - luA > 10_000
  if (lancementUefn === 'demarre' && !perdu) return { off: tr("UEFN démarre…"), texte: tr("UEFN démarre : choisissez le projet dans UEFN, il se reliera tout seul.") }
  if (lancementUefn === 'ouvert') return { off: tr("UEFN est ouvert…"), texte: tr("UEFN est encore ouvert (ou finit de se fermer) : le bouton revient dès qu'il est fermé.") }
  if (lancementUefn === 'se_ferme') return { off: tr("UEFN se ferme…"), texte: tr("UEFN finit de se fermer : le bouton revient dans quelques secondes.") }
  return null
}
/** Où l'on en était (#1366), pour que F5 rouvre la même map et le même onglet. Gardé dans `sessionStorage` : il survit à
 *  un rechargement, pas à la fermeture de Forge, qui repart de l'écran d'ouverture. */
type Reprise = { compte: number; map: number; section: Section; tache: number | null; taches: number[]; doc: 'pages' | 'plan' | 'tableau'; page: number | null; vue: 'map' | 'gerer' }
const CLE_REPRISE = 'pop.forge.reprise'
const lireReprise = (): Reprise | null => { try { return JSON.parse(sessionStorage.getItem(CLE_REPRISE) ?? 'null') } catch { return null } }
const garderReprise = (r: Reprise | null) => {
  try { if (r) sessionStorage.setItem(CLE_REPRISE, JSON.stringify(r)); else sessionStorage.removeItem(CLE_REPRISE) } catch { /* stockage indisponible */ }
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
  const [perso, setPerso] = useState(false)
  const [section, choisirSection] = useState<Section>(lien.map ? (lien.page ? 'documentation' : 'agents') : 'accueil')
  // Un écran de Forge quitte l'écran du site ouvert.
  // Forge simple (#1169) : la page Agents vit dans l'onglet Studio ; tout ce qui menait à « Agents » y mène.
  const setSection = (s: Section) => { if (cheminSite(window.location.pathname)) navigate('/forge'); choisirSection(s === 'agents' && app.me && app.me.ui_prefs?.forge_simple !== false ? 'studio' : s) }
  // Écran d'accueil (#1114, décision du 08/12 précisée) : en mode simple, « Studio » (#1169) ; sinon l'Accueil.
  const accueilSimple = (): Section => app.me?.ui_prefs?.forge_simple !== false ? 'studio' : 'accueil'
  const accueilChoisi = useRef(false)
  const mapReprise = useRef<number | null>(null)
  useEffect(() => {
    if (accueilChoisi.current || !app.me) return
    accueilChoisi.current = true
    // F5 (#1366) : même map, même onglet. Un autre compte ou une map disparue : écran d'ouverture, comme au lancement.
    const r = lien.map ? null : lireReprise()
    if (r && r.compte === app.me.user.id && app.me.studios.some(s => s.maps.some(m => m.id === r.map))) {
      if (app.map?.id !== r.map) app.setMapId(r.map)
      mapReprise.current = mapVue.current === r.map ? null : r.map
      choisirSection(r.section); setTacheVue(r.tache); setTachesOuvertes(r.taches); setDocVue(r.doc); setPage(r.page); setVue(r.vue)
      setOuverture(false)
      return
    }
    if (!lien.map) choisirSection(s => s === 'accueil' ? accueilSimple() : s)
  }, [app.me])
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
  // Questions à boutons des IA (#590) : repère sur « Agents » et notification quand une nouvelle arrive, même sur la page
  // Agents (#891) ; « Voir » ouvre la discussion de l'agent sur sa question.
  const { enAttente: questionsIA } = useQuestionsIA(app.map?.id)
  const nbQuestions = useRef(0)
  useEffect(() => {
    const n = questionsIA.length
    const q = questionsIA[n - 1]
    if (n > nbQuestions.current && q) app.toast(tr("{0} vous pose une question.", [q.agent ?? tr("Votre IA")]), false, { label: tr("Voir"), run: () => { setSection('agents'); voirQuestion(q) } })
    nbQuestions.current = n
  }, [questionsIA.length])
  const [leo, setLeo] = useState(false)
  // Anciennes Vérifications (#884) : contrôle du niveau dans Lancer et suivre → Vérification, scénarios dans → Test.
  const allerForge = (s: Cible) => {
    if (s !== 'verifier' && s !== 'tester') { setSection(s); return }
    if (app.map) ouvrirPOP(`/map/${app.map.id}/lancer?onglet=${s === 'verifier' ? 'verification' : 'test'}`)
    else setSection('accueil')
  }
  const allerLeo = (to: string) => {
    if (to.startsWith('forge:')) { const sec = to.slice(6) as Cible; if (sec === 'accueil') setVue('map'); allerForge(sec); return }
    const p = resolvePath(to, app.map?.id, app.studio?.id)
    if (p.startsWith('/')) ouvrirPOP(p); else ouvrirExterne(p)
  }
  const prendre = (n: number) => { setMission(null); setTacheCible(n); setDemande(Date.now()); setSection('agents') }
  // « Démarrer un agent » du studio (#1114) : la page Agents ouvre un nouvel agent et sa discussion.
  const [nouvelAgent, setNouvelAgent] = useState(0)
  const demarrerAgent = () => { setMission(null); setTacheCible(null); setNouvelAgent(Date.now()); setSection('agents') }
  // Forge simple (#1061) : un clic sur une tâche de « Ma map » ouvre sa vue, avec l'IA qui y travaille.
  const [tacheVue, setTacheVue] = useState<number | null>(null)
  // Onglets façon navigateur (#1079) : une tâche ouverte a son onglet, fermable ; ils sont propres à la map.
  const [tachesOuvertes, setTachesOuvertes] = useState<number[]>([])
  const [docVue, setDocVue] = useState<'pages' | 'plan' | 'tableau'>('pages')
  const { data: taches, reload: relireTachesOnglets } = useLoad<any[]>(app.map ? `/api/maps/${app.map.id}/tasks` : null, [app.map?.id])
  useLive(['tasks'], relireTachesOnglets)
  // Agent coupé ou en lecture seule, d'ici ou d'un autre PC (#1384).
  useLive(['mode'], recopierAgents)
  const voirTache = (n: number) => { setTachesOuvertes(l => l.includes(n) ? l : [...l, n]); setTacheVue(n); setSection('tache') }
  const fermerTache = (n: number) => {
    const l = tachesOuvertes.filter(x => x !== n)
    setTachesOuvertes(l)
    if (section === 'tache' && tacheVue === n) { if (l.length) { setTacheVue(l[l.length - 1]) } else setSection('accueil') }
  }
  const mapVue = useRef(app.map?.id)
  useEffect(() => {
    if (mapVue.current === app.map?.id) return
    mapVue.current = app.map?.id
    // La map que F5 rouvre garde ses onglets (#1366) ; d'ici à ce qu'elle soit choisie, rien ne change.
    if (mapReprise.current !== null) { if (app.map?.id === mapReprise.current) mapReprise.current = null; return }
    setTachesOuvertes([])
    choisirSection(s => s === 'tache' || s === 'studio' || s === 'docs' ? accueilSimple() : s)
  }, [app.map?.id])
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
      const e = await invoke<string>('etat_relais')
      setEtat(e)
      setLiaison(await invoke<Liaison>('liaison'))
      const l = await invoke<Lancement>('etat_lancement')
      const perime = attenteLancement && Date.now() - attenteDepuis < 5000 && (l === 'libre' || l === 'echoue')
      if (!perime) majLancement(l)
      // Lancement de Forge sans suite (#881) : UEFN jamais apparu, ou fermé avant de se relier.
      // Une lecture partie avant le lancement peut revenir après : on ne juge qu'au-delà de 5 s.
      if (attenteLancement && uefnOuvert(e)) attenteLancement = false
      else if (attenteLancement && l !== 'demarre' && Date.now() - attenteDepuis > 5000) {
        attenteLancement = false
        app.toast(l === 'ouvert' ? tr("UEFN est ouvert mais pas encore relié : choisissez le projet dans UEFN.") : tr("UEFN ne s'est pas lancé, ou s'est fermé avant de se relier : vous pouvez recommencer."), l !== 'ouvert')
      }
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
  // Liaison automatique (#1367) : le projet ouvert dans UEFN qui porte le nom d'une seule map non reliée (studio où l'on
  // peut éditer) est relié tout seul, quel que soit l'écran. Le relais de Forge ne le fait que s'il a déjà un lien
  // (forge/src/relay.rs) : sur une installation neuve, c'est ici, avec la session du compte. Une fois par projet.
  const reliesAuto = useRef(new Set<string>())
  useEffect(() => {
    if (!invoke || !projetOuvert || !app.me) return
    const liens = liaison && memeServeur(liaison.serveur, location.origin) ? liaison.liens ?? [] : []
    const cle = dossierNormal(projetOuvert)
    if (reliesAuto.current.has(cle) || liens.some(l => dossierNormal(l.projet) === cle)
      || (liaison?.ignores ?? []).some(i => dossierNormal(i) === cle)) return
    const nom = nomDossier(projetOuvert).toLowerCase()
    const maps = app.me.studios.filter(s => ['member', 'admin', 'owner'].includes(s.role))
      .flatMap(s => s.maps).filter(m => m.name.toLowerCase() === nom)
    if (maps.length !== 1 || liens.some(l => l.map.toLowerCase() === nom)) return
    reliesAuto.current.add(cle)
    relierProjet(invoke, maps[0].id, projetOuvert)
      .then(() => { app.toast(tr("{0} est relié à son projet UEFN.", [maps[0].name])); lire() })
      .catch((e: any) => app.toast(String(e?.message ?? e), true))
  }, [invoke, projetOuvert, liaison, app.me])
  // Écran d'ouverture (#537) : « Que voulez-vous faire ? » à chaque lancement, sauf lien d'ouverture du site (#297) ou
  // réglage « ne plus afficher » (préférence du compte). Ensuite, l'Accueil montre la map choisie, ou tout (« Gérer »).
  const [ouverture, setOuverture] = useState<boolean | null>(lien.map || site ? false : null)
  // Forge simple (#1060, décision du 08/12) : par défaut, ni écran d'ouverture ni barre latérale, seulement « Ma map ».
  // « Interface complète » (menu du profil) rend tout ; le choix est gardé sur le compte (ui_prefs.forge_simple).
  const simple = app.me?.ui_prefs?.forge_simple !== false
  // #1169 : un lien de Forge (ou le passage en mode simple) qui arrive sur « Agents » ouvre l'onglet Studio.
  useEffect(() => { if (app.me && simple && section === 'agents') choisirSection('studio') }, [app.me, simple, section])
  // #1076 : en mode simple aussi, ouvrir une map ou en créer une (sauf réglage « ne plus afficher »).
  useEffect(() => { if (ouverture === null && app.me) setOuverture(o => o ?? app.me!.ui_prefs?.forge_ouverture !== false) }, [app.me, ouverture])
  // Forge simple (#1062) : sans IA connectée au compte, seul « Connectez votre IA » s'affiche.
  const iaCompte = useAccountAI(false)
  // Forge simple (#1062) : au lancement et au choix d'une map, UEFN s'ouvre seul sur son projet s'il est fermé (une fois
  // par map ; un lancement qui échoue n'est pas répété, le bandeau propose de recommencer).
  const lanceePour = useRef<number | null>(null)
  useEffect(() => {
    if (!invoke || !simple || !app.map || !liaison || codeEtat(etat) !== 'ferme' || lancementUefn !== 'libre' || lanceePour.current === app.map.id) return
    if (!memeServeur(liaison.serveur, location.origin)) return
    const projet = (liaison.liens ?? []).find(l => l.map.toLowerCase() === app.map!.name.toLowerCase())?.projet
    if (!projet) return
    lanceePour.current = app.map.id
    lancerUefn(invoke, projet).then(m => app.toast(m)).catch((e: any) => app.toast(String(e?.message ?? e), true))
  }, [simple, app.map?.id, etat, liaison])
  const changerInterface = async (s: boolean) => {
    try { await api.put('/api/me/ui-prefs', { ...(app.me?.ui_prefs ?? {}), forge_simple: s }); await app.reload() } catch (e: any) { app.toast(String(e?.message ?? e), true); return }
    if (s) { navigate('/forge'); choisirSection('studio') }
  }
  const [vue, setVue] = useState<'map' | 'gerer'>('map')
  // Retient où l'on en est pour F5 (#1366) ; sur l'écran d'ouverture, rien à reprendre.
  useEffect(() => {
    if (ouverture === null || !app.me) return
    garderReprise(!ouverture && app.map ? { compte: app.me.user.id, map: app.map.id, section, tache: tacheVue, taches: tachesOuvertes, doc: docVue, page, vue } : null)
  }, [ouverture, app.me?.user.id, app.map?.id, section, tacheVue, tachesOuvertes, docVue, page, vue])
  // F5 recharge Forge, comme l'ancien menu de Windows.
  useEffect(() => {
    const f = (e: KeyboardEvent) => { if (e.key === 'F5') { e.preventDefault(); location.reload() } }
    window.addEventListener('keydown', f); return () => window.removeEventListener('keydown', f)
  }, [])

  // Ouverte dans un navigateur : page de téléchargement de Forge (#80).
  if (!invoke) return <TelechargerForge />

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
    app.setMapId(mapId); setVue('map'); setSection(simple ? 'studio' : 'accueil'); setOuverture(false)
    const projet = (liaison?.liens ?? []).find(l => l.map.toLowerCase() === nom.toLowerCase())?.projet
    if (projet && !uefnOuvert(etat)) {
      lanceePour.current = mapId
      try { app.toast(await lancerUefn(invoke, projet)) } catch (e: any) { app.toast(String(e?.message ?? e), true) }
    }
  }
  if (ouverture === null) return null
  if (ouverture) return <div className="forge-shell">
    <TitleBar invoke={invoke} />
    <div className={'app forge forge-ouverture-app' + (app.dark ? ' dark' : '')}>
      <Ouverture invoke={invoke} liaison={liaison} choisir={choisirMap} gerer={simple ? undefined : () => { setVue('gerer'); setSection('accueil'); setOuverture(false) }} />
    </div>
  </div>

  // UEFN sur son écran d'accueil (#1376) ou sur un projet non relié (#1379) : le voyant ne nomme pas la map.
  const sansProjet = uefnOuvert(etat) && codeEtat(etat) !== 'connecte'
  const badgeRelais = <span className="badge" title={tr("État du relais")}><span aria-hidden="true" style={{ width: 8, height: 8, borderRadius: '50%', background: ailleurs || sansProjet ? 'var(--accent)' : relie ? 'var(--tg)' : 'var(--red)' }} />{ailleurs ? nomDossier(projetCourant!) + ' · ' + tr("UEFN ouvert sur {0}", [ailleurs.nom]) : relie && projetCourant && !sansProjet ? nomDossier(projetCourant) + ' · ' + libelleEtat(etat) : libelleEtat(etat)}</span>
  const surMaMap = simple && !site && section === 'accueil'
  // Sans IA connectée au compte (#1062), « Connecte ton IA » remplace l'écran d'accueil : « Ma map » ou le studio (#1114).
  const sansIA = simple && !site && (section === 'accueil' || section === 'studio') && iaCompte.connectee === false
  return <div className="forge-shell">
  <TitleBar invoke={invoke} />
  <div className={'app forge' + (simple ? ' simple' : '') + (app.dark ? ' dark' : '')}>
    {simple && <header className="forge-simple-barre">
      <img src="/logo.png" alt="POP" style={{ height: 28 }} />
      <ForgeMapPicker ouvrir={ouvrirPOP} />
      {!!site && <button className="btn sm forge-simple-retour" onClick={() => { navigate('/forge'); choisirSection('accueil') }}>{tr("← Ma map")}</button>}
      <div style={{ flex: 1 }} />
      {badgeRelais}
      {app.map && <CourrierAgents mapId={app.map.id} />}
      <Cloche />
      <button className="iconbtn" aria-label={app.dark ? tr("Thème clair") : tr("Thème sombre")} onClick={app.toggleDark}>{app.dark ? <Sun size={20} strokeWidth={1.5} /> : <Moon size={20} strokeWidth={1.5} />}</button>
      <ProfileMenu invoke={invoke} onReglages={() => setSection('reglages')} actif={section === 'reglages'} simple changerInterface={changerInterface} ecran={section} />
    </header>}
    {simple && app.map && !(sansIA) && <Onglets actif={site ? null : section === 'tache' ? tacheVue : section === 'agents' ? 'studio' : section === 'accueil' || section === 'studio' || section === 'docs' ? section : null}
      taches={tachesOuvertes} titreTache={n => taches?.find((t: any) => t.number === n)?.title ?? ''}
      aller={o => { if (site) navigate('/forge'); if (o === 'studio') { setMission(null); setTacheCible(null) } if (typeof o === 'number') voirTache(o); else choisirSection(o) }} fermer={fermerTache} />}
    {simple ? null
    : <aside className="side">
      <div className="brand" style={{ flexDirection: 'column', alignItems: 'center', gap: 4, position: 'relative' }}>
        <img src="/logo.png" alt="POP" style={{ height: 40 }} />
        <span style={{ fontSize: 12, letterSpacing: '.14em', textTransform: 'uppercase', color: 'rgb(163,163,163)' }}>Forge</span>
        {/* #944 : roue dentée « Personnaliser le menu », à côté du logo. */}
        <button type="button" className="forge-perso-btn" aria-haspopup="dialog" aria-expanded={perso} aria-label={tr("Personnaliser le menu")} title={tr("Personnaliser le menu")} onClick={() => setPerso(o => !o)}><Settings size={18} strokeWidth={1.5} /></button>
      </div>
      <ForgeMapPicker ouvrir={ouvrirPOP} />
      <NavForge section={site ? null : section} site={site} aller={setSection} badges={{ agents: questionsIA.length }} perso={perso} fermerPerso={() => setPerso(false)} />
      <div style={{ flex: 1 }} />
      {/* #880 : Discord et le profil forment le pied de la barre, collé en bas : seule la liste des onglets défile. */}
      <div className="forge-side-pied">
      {/* #576 : lien Discord comme sur le site ; dans Forge, la navigation vers un site externe l'ouvre dans le
          navigateur du système (autorise() de forge/src/main.rs), jamais dans la fenêtre de Forge. */}
      <a className="discord-lien" href={DISCORD} title={tr("Rejoindre le Discord de POP")} aria-label={tr("Rejoindre le Discord de POP")} onClick={e => { e.preventDefault(); ouvrirExterne(DISCORD) }}>
        <svg width="20" height="20" viewBox="0 0 24 24" aria-hidden="true"><path fill="#5865F2" d="M20.32 4.37a19.8 19.8 0 0 0-4.89-1.52.07.07 0 0 0-.08.04c-.21.38-.44.87-.61 1.25a18.3 18.3 0 0 0-5.49 0 12.6 12.6 0 0 0-.62-1.25.08.08 0 0 0-.08-.04 19.7 19.7 0 0 0-4.88 1.52.07.07 0 0 0-.03.03C.53 9.05-.32 13.58.1 18.06a.08.08 0 0 0 .03.06 19.9 19.9 0 0 0 5.99 3.03.08.08 0 0 0 .08-.03c.46-.63.87-1.3 1.23-1.99a.08.08 0 0 0-.04-.11 13.1 13.1 0 0 1-1.87-.89.08.08 0 0 1-.01-.13l.37-.29a.07.07 0 0 1 .08-.01c3.93 1.79 8.18 1.79 12.06 0a.07.07 0 0 1 .08.01l.37.29a.08.08 0 0 1-.01.13c-.6.35-1.22.65-1.87.89a.08.08 0 0 0-.04.11c.36.7.77 1.36 1.23 1.99a.08.08 0 0 0 .08.03 19.8 19.8 0 0 0 6-3.03.08.08 0 0 0 .03-.06c.5-5.18-.84-9.67-3.55-13.66a.06.06 0 0 0-.03-.03ZM8.02 15.33c-1.18 0-2.16-1.08-2.16-2.42 0-1.33.96-2.42 2.16-2.42 1.21 0 2.18 1.1 2.16 2.42 0 1.34-.96 2.42-2.16 2.42Zm7.97 0c-1.18 0-2.15-1.08-2.15-2.42 0-1.33.95-2.42 2.15-2.42 1.21 0 2.18 1.1 2.16 2.42 0 1.34-.95 2.42-2.16 2.42Z"/></svg>
        <span className="lbl">Discord</span>
      </a>
      <ProfileMenu invoke={invoke} onReglages={() => setSection('reglages')} actif={section === 'reglages'} changerInterface={changerInterface} ecran={section} />
      </div>
    </aside>}
    <div className="main">
      {!simple && <div className="top" style={{ display: 'flex', alignItems: 'center', flexWrap: 'wrap' }}>
        <div className="forge-crumb" style={{ display: 'flex', gap: 8 }}><span className="muted">Forge</span><span className="muted">/</span><span>{titre}</span></div>
        {badgeRelais}
        <div style={{ flex: 1 }} />
        {app.map && <CourrierAgents mapId={app.map.id} />}
        <Cloche />
        <button className="iconbtn" aria-label={app.dark ? tr("Thème clair") : tr("Thème sombre")} onClick={app.toggleDark}>{app.dark ? <Sun size={20} strokeWidth={1.5} /> : <Moon size={20} strokeWidth={1.5} />}</button>
      </div>}
      <div className="scroll" id="contenu" tabIndex={-1}>
      {site ? <>
        <ForgeDictee invoke={invoke} />
        <Didacticiel key={site} page={site.match(/^\/map\/\d+\/?([^/]*)/)?.[1] || (site.startsWith('/map/') ? 'dashboard' : site.split('/')[1])} />
        {app.map && site.startsWith('/map/') && <BandeauNonEnregistreMap />}
        <Routes location={{ ...loc, pathname: site }}>{siteRoutes()}</Routes>
      </> : <main className={'content forge-contenu' + ((section === 'agents' || (simple && section === 'studio') || section === 'plan' || (section === 'docs' && docVue !== 'pages')) ? ' plein' : '')}>
        {(section === 'accueil' || section === 'reglages' || (simple && section === 'studio')) && <AdresseRelais invoke={invoke} liaison={liaison} relire={lire} />}
        <ForgeDictee invoke={invoke} />
        {section !== 'reglages' && section !== 'tache' && !surMaMap && <Didacticiel page={'forge-' + section} />}
        {app.map && section !== 'reglages' && !sansIA && <Bandeau mapId={app.map.id} nomMap={app.map.name} etat={etat} aller={allerForge} invoke={invoke} projet={projetCourant} ailleurs={ailleurs} liens={liaison && memeServeur(liaison.serveur, location.origin) ? liaison.liens ?? [] : []} relire={lire} />}
        {app.map && !sansIA && <BandeauNonEnregistreMap />}
        {sansIA ? <ForgeConnecteIA />
          : surMaMap ? (app.map ? <ForgeMaMap mapId={app.map.id} ouvrirTache={voirTache} /> : <p className="muted">{tr("Choisissez une map.")}</p>)
          : section === 'tache' ? (app.map && tacheVue ? <ForgeTache mapId={app.map.id} numero={tacheVue} invoke={invoke} etat={etat} retour={() => setSection('accueil')} confier={prendre}
              lancerUefn={projetCourant ? () => { lancerUefn(invoke, projetCourant).then(m => app.toast(m)).catch((e: any) => app.toast(String(e?.message ?? e), true)) } : undefined} /> : <p className="muted">{tr("Choisissez une map.")}</p>)
          : section === 'accueil' ? (vue === 'map' && app.map
            ? <AccueilMap invoke={invoke} etat={etat} liaison={liaison} ouvert={projetOuvert} projetLu={projetLu} aller={allerForge} prendre={prendre} envoyerAIA={envoyerAIA} ouvrirPage={id => allerPages(id ? `/pages/${id}` : '/pages')} changer={() => setOuverture(true)} gerer={() => setVue('gerer')} />
            : <Accueil invoke={invoke} etat={etat} liaison={liaison} relie={relie} relire={lire} aller={allerForge} prendre={prendre} retour={app.map ? () => setVue('map') : undefined} />)
          : section === 'reglages' ? <Reglages invoke={invoke} />
          : section === 'agents' ? (app.map ? <ForgeAgents mapId={app.map.id} tache={mission ? null : tacheCible ?? (app.map.id === lien.map ? lien.tache : null)} demande={tacheCible ? demande : undefined} mission={mission} nouvelAgent={nouvelAgent || undefined} invoke={invoke} /> : <p className="muted">{tr("Choisissez une map.")}</p>)
          // Studio de Forge simple (#1169) : la scène, puis la page Agents (créer, parler, mode auto, questions…), puis les membres.
          : section === 'studio' ? (app.map ? <ForgeEquipe mapId={app.map.id} ouvrir={ouvrirPOP} demarrerAgent={demarrerAgent} voirQuestion={q => { setSection('agents'); voirQuestion(q) }}
              agents={simple ? <ForgeAgents mapId={app.map.id} tache={mission ? null : tacheCible ?? (app.map.id === lien.map ? lien.tache : null)} demande={tacheCible ? demande : undefined} mission={mission} nouvelAgent={nouvelAgent || undefined} invoke={invoke} /> : undefined} /> : <p className="muted">{tr("Choisissez une map.")}</p>)
          : section === 'docs' ? (app.map ? <div className="stack" style={{ gap: 14, height: '100%' }}>
              <div className="forge-seg" role="tablist" aria-label={tr("Documents")}>
                {([['pages', tr("Documentation")], ['plan', tr("Plan 2D")], ['tableau', tr("Tableau blanc")]] as const).map(([k, l]) =>
                  <button key={k} role="tab" aria-selected={docVue === k} className={docVue === k ? 'on' : ''} onClick={() => setDocVue(k)}>{l}</button>)}
              </div>
              {docVue === 'pages' ? <NavPagesCtx.Provider value={{ pid: page ? String(page) : undefined, aller: allerPages }}><Pages /></NavPagesCtx.Provider>
                : docVue === 'plan' ? <Plan2D /> : <Board />}
            </div> : <p className="muted">{tr("Choisissez une map.")}</p>)
          : section === 'equipe' ? (app.map ? <ForgeEquipe mapId={app.map.id} ouvrir={ouvrirPOP} voirQuestion={q => { setSection('agents'); voirQuestion(q) }} /> : <p className="muted">{tr("Choisissez une map.")}</p>)
          : section === 'plan' ? (app.map ? <Plan2D /> : <p className="muted">{tr("Choisissez une map.")}</p>)
          : section === 'documentation' ? (app.map ? <NavPagesCtx.Provider value={{ pid: page ? String(page) : undefined, aller: allerPages }}><Pages /></NavPagesCtx.Provider> : <p className="muted">{tr("Choisissez une map.")}</p>)
          : section === 'bibliotheque' ? <Bibliotheque mapId={app.map?.id ?? null} studioId={app.studio?.id ?? null} />
          : section === 'outils' ? (app.map ? <ForgeOutils mapId={app.map.id} allerAgents={() => setSection('agents')} allerBibliotheque={() => setSection('bibliotheque')} invoke={invoke} /> : <p className="muted">{tr("Choisissez une map.")}</p>)
            : <AVenir section={section} titre={titre ?? ''} />}
      </main>}
      </div>
    </div>
    {/* Léo dans Forge (#587) : même bouton et même panneau que le site ; les écrans de Forge s'ouvrent ici, le site et
        les liens externes dans le navigateur du système. */}
    {app.map && !leo && <button className="popy-fab" aria-label={tr("Léo, assistant intégré")} data-tip={tr("Léo, votre assistant")} onClick={() => setLeo(true)}><LeoVisage size={56} /></button>}
    {leo && <GuideDrawer forge naviguer={allerLeo} onClose={() => setLeo(false)} />}
    <CreateHost />
    {/* Mode travail automatique (#1064) : tourne quel que soit l'écran ouvert. */}
    {app.map && <PiloteAuto mapId={app.map.id} invoke={invoke} etat={etat} />}
  </div>
  </div>
}

/** Onglets de Forge simple (#1079), comme ceux d'un navigateur : trois fixes, puis une tâche par onglet (fermable). */
type Onglet = 'accueil' | 'studio' | 'docs'
function Onglets({ actif, taches, titreTache, aller, fermer }: {
  actif: Onglet | number | Section | null; taches: number[]; titreTache: (n: number) => string
  aller: (o: Onglet | number) => void; fermer: (n: number) => void
}) {
  // Le studio en premier (#1114) : c'est l'écran d'accueil, d'où l'on démarre son agent.
  // « Studio » (#1169) : la scène et la page Agents réunies ; les discussions avec les agents se rouvrent toujours d'ici.
  const fixes: [Onglet, string, any][] = [['studio', tr("Studio"), Users], ['accueil', tr("Ma map"), Home], ['docs', tr("Documents"), FileText]]
  return <nav className="forge-onglets" role="tablist" aria-label={tr("Onglets")}>
    {fixes.map(([k, l, I]) => <button key={k} role="tab" aria-selected={actif === k} className={'forge-onglet' + (actif === k ? ' on' : '')} onClick={() => aller(k)}>
      <I size={15} strokeWidth={1.75} aria-hidden="true" /><span className="forge-onglet-titre">{l}</span>
    </button>)}
    {taches.map(n => <div key={n} role="tab" aria-selected={actif === n} className={'forge-onglet tache' + (actif === n ? ' on' : '')}>
      <button className="forge-onglet-ouvrir" title={`#${n} ${titreTache(n)}`} onClick={() => aller(n)}><span className="forge-onglet-titre">#{n} {titreTache(n)}</span></button>
      <button className="forge-onglet-fermer" aria-label={tr("Fermer l'onglet #{0}", [n])} title={tr("Fermer")} onClick={() => fermer(n)}><X size={13} strokeWidth={2} /></button>
    </div>)}
  </nav>
}

/** Barre de titre de Forge (retour de Kl1600 du 24/11) : remplace le cadre et le menu de Windows. Glisser déplace la
 * fenêtre, un double-clic l'agrandit ; boutons réduire, agrandir et fermer à droite, comme sous Windows. */
function TitleBar({ invoke }: { invoke: Invoke }) {
  const fen = (action: string) => { invoke('fenetre', { action }).catch(() => {}) }
  // #1090 : la version installée, pour voir d'un coup d'œil si une mise à jour est passée.
  const version = useVersionForge(invoke)
  // #1197 : un clic sur la version vérifie tout de suite s'il y a une mise à jour ; une nouvelle version fait apparaître
  // « Mettre à jour vers … » (MajForge, même événement que le bouton des Réglages).
  const [verif, setVerif] = useState<{ etat: 'encours' | 'ajour' | 'erreur'; texte?: string } | null>(null)
  const effacer = useRef<ReturnType<typeof setTimeout>>()
  useEffect(() => () => clearTimeout(effacer.current), [])
  const verifier = async () => {
    if (verif?.etat === 'encours') return
    clearTimeout(effacer.current)
    setVerif({ etat: 'encours' })
    try {
      const n = await invoke<{ version: string; notes?: string } | null>('maj_etat')
      if (n) { window.dispatchEvent(new CustomEvent('pop-forge-maj', { detail: n })); setVerif(null); return }
      setVerif({ etat: 'ajour' })
    } catch (e: any) { setVerif({ etat: 'erreur', texte: String(e?.message ?? e) }) }
    effacer.current = setTimeout(() => setVerif(null), 5000)
  }
  return <div className="forge-titlebar" onMouseDown={e => { if (e.button === 0 && e.detail === 1 && !(e.target as HTMLElement).closest('button')) fen('deplacer') }}
    onDoubleClick={e => { if (!(e.target as HTMLElement).closest('button')) fen('agrandir') }}>
    <span className="forge-titlebar-nom">POP Forge{version && <button className="forge-titlebar-version" onClick={verifier}
      title={tr("Vérifier les mises à jour")} aria-label={tr("Version {0} : vérifier les mises à jour", [version])}>{version}</button>}</span>
    {verif && <span className={'forge-titlebar-verif' + (verif.etat === 'erreur' ? ' err' : '')} role="status" title={verif.texte}>
      {verif.etat === 'encours' ? tr("Vérification…") : verif.etat === 'ajour' ? tr("À jour") : tr("Vérification impossible : {0}", [verif.texte ?? ''])}
    </span>}
    <MajForge invoke={invoke} />
    <div style={{ flex: 1 }} />
    <button aria-label={tr("Réduire")} title={tr("Réduire")} onClick={() => fen('reduire')}><Minus size={16} strokeWidth={1.5} /></button>
    <button aria-label={tr("Agrandir")} title={tr("Agrandir")} onClick={() => fen('agrandir')}><Square size={13} strokeWidth={1.5} /></button>
    <button className="fermer" aria-label={tr("Fermer")} title={tr("Fermer")} onClick={() => fen('fermer')}><X size={17} strokeWidth={1.5} /></button>
  </div>
}

/** Profil en bas de la barre latérale, avec son menu (comme sur le site) : Réglages y est rangé. */
function ProfileMenu({ invoke, onReglages, actif, simple, changerInterface, ecran }: { invoke: Invoke; onReglages: () => void; actif: boolean; simple?: boolean; changerInterface: (simple: boolean) => void
  /** Écran ouvert, envoyé avec un signalement (#1343). */
  ecran: string }) {
  const [signaler, setSignaler] = useState(false)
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
    // Forge simple (#1060) : bouton dans la barre du haut, le menu s'ouvre dessous, aligné à droite.
    if (simple) { setPlace({ top: r.bottom + 8, right: Math.max(8, window.innerWidth / r.k - r.right), left: 'auto', bottom: 'auto' }); return }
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
    {signaler && <Signalement invoke={invoke} version={version ?? undefined} ecran={ecran} onClose={() => setSignaler(false)} />}
    {ouvert && <div ref={menu} role="menu" className="forge-menu" style={place}>
      {version && <div className="small muted" style={{ padding: '6px 12px 4px' }}>POP Forge {version}</div>}
      <button role="menuitem" onClick={choisir(() => changerInterface(!simple))}>{simple ? tr("Interface complète") : tr("Interface simple")}</button>
      <button role="menuitem" onClick={choisir(onReglages)}>{tr("Réglages")}</button>
      <button role="menuitem" onClick={choisir(() => ouvrirPOP('/parametres?onglet=ia'))}>{tr("IA connectées")}</button>
      <button role="menuitem" onClick={choisir(() => ouvrirPOP('/nouveautes'))}>{tr("Nouveautés")}</button>
      <button role="menuitem" onClick={choisir(() => ouvrirPOP('/aide'))}>{tr("Aide et support")}</button>
      <button role="menuitem" onClick={choisir(() => setSignaler(true))}>{tr("Signaler un problème")}</button>
      <button role="menuitem" onClick={choisir(app.toggleDark)}>{tr("Thème")}<span>{app.dark ? tr("Sombre") : tr("Clair")}</span></button>
      <hr />
      <button role="menuitem" onClick={choisir(() => invoke('action_forge', { id: 'etat' }).catch(() => {}))}>{tr("Page d'état du relais")}</button>
      <button role="menuitem" onClick={choisir(() => invoke('action_forge', { id: 'changer' }).catch(() => {}))}>{tr("Changer l'adresse de POP")}</button>
      <button role="menuitem" onClick={choisir(() => location.reload())}>{tr("Recharger")}<span>F5</span></button>
      <hr />
      <button role="menuitem" title={tr("S'ouvre dans le navigateur")} onClick={choisir(() => ouvrirSite('/parametres'))}>{tr("Mon compte")}<ExternalLink size={14} /></button>
      <button role="menuitem" title={tr("S'ouvre dans le navigateur")} onClick={choisir(() => ouvrirSite('/abonnement'))}>{tr("Mon abonnement")}<ExternalLink size={14} /></button>
      <button role="menuitem" onClick={choisir(async () => { await deconnecter(); location.reload() })}>{tr("Se déconnecter")}</button>
    </div>}
    {simple ? <button ref={bouton} className="forge-profil-mini" aria-haspopup="menu" aria-expanded={ouvert} aria-label={tr("Menu du profil")} title={app.me?.user.name} onClick={() => setOuvert(o => !o)}>
      <span aria-hidden="true" className="forge-avatar">{(app.me?.user.name ?? '?').slice(0, 1).toUpperCase()}</span>
    </button>
    : <button ref={bouton} className={'forge-profil' + (ouvert || actif ? ' on' : '')} aria-haspopup="menu" aria-expanded={ouvert} onClick={() => setOuvert(o => !o)}>
      <span aria-hidden="true" className="forge-avatar">{(app.me?.user.name ?? '?').slice(0, 1).toUpperCase()}</span>
      <span style={{ flex: 1, minWidth: 0, display: 'flex', flexDirection: 'column', lineHeight: 1.25, textAlign: 'left' }}>
        <span style={{ overflow: 'hidden', textOverflow: 'ellipsis', whiteSpace: 'nowrap' }}>{app.me?.user.name}</span>
        <span style={{ fontSize: 12, color: 'rgb(163,163,163)' }}>{app.me?.analyse ? 'Forge Pro' : app.me?.beta ? tr("Accès bêta · maps illimitées") : tr("Version gratuite · 1 map")}</span>
      </span>
      <ChevronsUpDown size={16} color="rgb(163,163,163)" />
    </button>}
  </div>
}

/** Cloche : les notifications du compte, lues dans Forge ; le lien d'une notification ouvre son écran dans Forge
 * (#846, #874). */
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
  // Une ligne de réglage (#879) : libellé et aide courte à gauche, contrôle aligné à droite ; un trait entre les lignes.
  const ligne = (label: string, detail: string, action: React.ReactNode) =>
    <div className="li forge-reglage"><span className="forge-reglage-texte"><span>{label}</span>{detail && <span className="small muted">{detail}</span>}</span>{action && <span className="forge-reglage-ctrl">{action}</span>}</div>
  // Chaque catégorie est sa propre carte, avec son titre et une phrase (#879, retour de Kl1600 du 30/11).
  const carte = (id: string, titre: string, phrase: string, contenu: React.ReactNode) =>
    <section id={'reglages-' + id} className="card forge-reglages-carte" aria-labelledby={'reglages-' + id + '-t'}>
      <h2 id={'reglages-' + id + '-t'}>{titre}</h2>
      <p className="sub">{phrase}</p>
      <div className="forge-reglages-lignes">{contenu}</div>
    </section>
  // Option « Assets Fortnite » de la map (#1103, décision du 08/12) : POP Forge travaille en 100 % custom ; seul un
  // admin du studio l'ouvre ici (aucun outil d'IA ne la change).
  const mapId = app.map?.id ?? null
  const { data: brief, reload: relireBrief } = useLoad<{ fortnite_assets?: boolean }>(mapId ? `/api/maps/${mapId}/brief` : null, [mapId])
  useLive(['brief'], relireBrief)
  const adminMap = ['admin', 'owner'].includes(app.role)
  const changerFortnite = async (ouvert: boolean) => {
    if (!mapId) return
    try {
      await api.patch(`/api/maps/${mapId}`, { fortnite_assets: ouvert })
      await relireBrief()
      app.toast(ouvert ? tr("Assets Fortnite ouverts : choisissez le style Fortnite dans le brief de style si vous le voulez.") : tr("Map en 100 % custom : les IA ne posent plus d’assets Fortnite."))
    } catch (e: any) { app.toast(e.message, true) }
  }
  const categories: [string, string][] = [['compte', tr("Compte")], ['map', tr("Map")], ['apparence', tr("Apparence")], ['dictee', tr("Dictée vocale")], ['maj', tr("Mises à jour")], ['aide', tr("Aide")], ['nouveautes', tr("Nouveautés")]]
  const [active, setActive] = useState('compte')
  // La catégorie lue est surlignée dans la navigation de la page : la dernière carte dont le haut a passé le haut de
  // la zone qui défile (ou la dernière tout en bas) ; une catégorie choisie dans la navigation le reste
  // jusqu'à ce qu'on défile soi-même.
  const choisie = useRef('')
  useEffect(() => {
    const zone = document.getElementById('contenu')
    if (!zone) return
    const lire = () => {
      const haut = zone.getBoundingClientRect().top + 120
      const enBas = zone.scrollTop + zone.clientHeight >= zone.scrollHeight - 4
      let k = categories[0][0]
      for (const [c] of categories) { const el = document.getElementById('reglages-' + c); if (el && (enBas || el.getBoundingClientRect().top <= haut)) k = c }
      setActive(choisie.current || k)
    }
    // Défiler soi-même (molette, clavier, barre) rend la main au calcul.
    const main = () => { choisie.current = '' }
    lire(); zone.addEventListener('scroll', lire, { passive: true })
    for (const ev of ['wheel', 'keydown', 'pointerdown', 'touchstart']) zone.addEventListener(ev, main, { passive: true })
    return () => { zone.removeEventListener('scroll', lire); for (const ev of ['wheel', 'keydown', 'pointerdown', 'touchstart']) zone.removeEventListener(ev, main) }
  }, [])
  const aller = (k: string) => { choisie.current = k; setActive(k); document.getElementById('reglages-' + k)?.scrollIntoView({ behavior: 'smooth', block: 'start' }) }
  return <div className="stack" style={{ gap: 24 }}>
    <div>
      <h1 className="forge-h1">{tr("Réglages")}</h1>
      <p className="sub">{tr("Votre compte, la map, l’apparence, la dictée, les mises à jour et l’aide de POP Forge.")}</p>
    </div>
    <div className="forge-reglages">
      <nav className="forge-reglages-nav" aria-label={tr("Catégories des réglages")}>
        {categories.map(([k, l]) => <button key={k} className={active === k ? 'on' : ''} aria-current={active === k ? 'true' : undefined} onClick={() => aller(k)}>{l}</button>)}
      </nav>
      <div className="forge-reglages-cartes">
        {carte('compte', tr("Compte"), tr("Le compte POP utilisé par Forge et les IA qui y sont connectées."), <>
          {ligne(app.me?.user.name ?? '', app.me?.user.email ?? '', <button className="linkbtn" title={tr("S'ouvre dans le navigateur")} onClick={() => ouvrirSite('/parametres')}>{tr("Gérer mon compte")}</button>)}
          {ligne(tr("IA connectées"), tr("Clés et mode lecture seule de chaque IA"), <button className="linkbtn" onClick={() => ouvrirPOP('/parametres?onglet=ia')}>{tr("Gérer")}</button>)}
        </>)}
        {carte('map', tr("Map"), app.map ? tr("Les réglages de {0}, pour toutes les IA qui y travaillent.", [app.map.name]) : tr("Choisissez une map pour voir ses réglages."), app.map && <>
          {ligne(tr("Assets Fortnite"), adminMap
            ? tr("Fermé : 100 % custom, tout en 3D Blender. Ouvert : le brief peut choisir le style Fortnite.")
            : tr("Seul un admin du studio change ce réglage. Fermé : 100 % custom, tout en 3D Blender."),
            <input type="checkbox" aria-label={tr("Assets Fortnite")} disabled={!adminMap || !brief} checked={!!brief?.fortnite_assets} onChange={e => changerFortnite(e.target.checked)} />)}
        </>)}
        {/* Réglages rangés par catégories (#768). */}
        {carte('apparence', tr("Apparence"), tr("La langue, le thème et ce que Forge montre à l’ouverture."), <>
          {ligne(tr("Langue"), tr("Aussi la langue de la dictée"), <LangPicker app />)}
          {ligne(tr("Thème"), tr("Clair ou sombre, aussi depuis l’icône en haut à droite"), <button className="btn" onClick={app.toggleDark}>{app.dark ? tr("Sombre") : tr("Clair")}</button>)}
          {ligne(tr("Écran d'ouverture"), tr("« Que voulez-vous faire ? » à chaque lancement de Forge"), <input type="checkbox" aria-label={tr("Écran d'ouverture")} checked={app.me?.ui_prefs?.forge_ouverture !== false} onChange={async e => {
            try { await api.put('/api/me/ui-prefs', { ...(app.me?.ui_prefs ?? {}), forge_ouverture: e.target.checked }); await app.reload() } catch (er: any) { app.toast(er.message, true) }
          }} />)}
          {ligne(tr("Didacticiels"), tr("Les bulles d’aide de chaque écran de Forge, vues une fois"), <button className="btn" disabled={!(app.me?.ui_prefs?.tours ?? []).some((t: string) => t.startsWith('forge-'))} onClick={async () => {
            // Comme Paramètres → Affichage sur le site (#533) ; ici, seulement les écrans de Forge (#542).
            const all = { ...(app.me?.ui_prefs ?? {}), tours: (app.me?.ui_prefs?.tours ?? []).filter((t: string) => !t.startsWith('forge-')) }
            try { await api.put('/api/me/ui-prefs', all); await app.reload(); app.toast(tr("Les didacticiels reviendront au prochain passage sur chaque écran de Forge.")) } catch (e: any) { app.toast(e.message, true) }
          }}>{tr("Revoir les didacticiels")}</button>)}
        </>)}
        {carte('dictee', tr("Dictée vocale"), tr("Dicter au lieu de taper, dans n’importe quel champ de Forge."), <>
          {ligne(tr("Raccourci"), tr("Gardez le raccourci appuyé dans un champ pour dicter ; transcrit sur votre PC"), <select className="field" style={{ width: 'auto' }} aria-label={tr("Raccourci de la dictée")} defaultValue={raccourci()} onChange={e => { choisirRaccourci(e.target.value as Raccourci); app.toast(tr("Raccourci de la dictée : {0}", [RACCOURCIS[e.target.value as Raccourci]])) }}>
            {Object.entries(RACCOURCIS).map(([k, v]) => <option key={k} value={k}>{v}</option>)}
          </select>)}
        </>)}
        {carte('maj', tr("Mises à jour"), tr("La version installée de Forge ; les mises à jour s’installent en un clic."), <>
          {ligne(tr("Version"), version ? `POP Forge ${version}` : tr("Version inconnue : cliquez « Vérifier les mises à jour »."), (!!version || !!invoke) && <button className="btn" disabled={verif === 'encours'} onClick={verifier}>{verif === 'encours' ? tr("Vérification…") : tr("Vérifier les mises à jour")}</button>)}
          {verif === 'ajour' && <p className="small" role="status" style={{ margin: '0 0 6px' }}>{tr("Forge est à jour.")}</p>}
        </>)}
        {carte('aide', tr("Aide"), tr("De quoi joindre à une demande d’aide quand quelque chose ne marche pas."), <>
          {ligne(tr("Diagnostic"), tr("État de Forge, du relais et de la map, à coller dans une demande d’aide. Le journal reste sur votre PC."), <span style={{ display: 'flex', gap: 8, flexWrap: 'wrap', justifyContent: 'flex-end' }}>
            <button className="btn" onClick={() => copierDiagnostic(false)}>{tr("Copier le diagnostic")}</button>
            {invoke && <button className="btn" onClick={() => copierDiagnostic(true)}>{tr("Copier les dernières lignes")}</button>}
            {invoke && <button className="btn" onClick={() => invoke('journal_ouvrir_dossier').catch(e => app.toast(journalIndisponible(e), true))}>{tr("Ouvrir le dossier des journaux")}</button>}
          </span>)}
        </>)}
        {carte('nouveautes', tr("Nouveautés"), tr("Ce qui a changé dans les dernières versions de Forge."), <>
          {nouveautes().slice(0, 6).map(n => <div key={n.version} className="li" style={{ alignItems: 'flex-start' }}>
            <span style={{ flex: 1 }}><b>{n.version}</b>{n.version === version && <span className="small muted"> · {tr("installée")}</span>}<span className="small muted"> · {n.date}</span>
              <ul className="small" style={{ margin: '4px 0 0', paddingLeft: 18 }}>{n.lignes.map((l, i) => <li key={i}>{l}</li>)}</ul></span>
          </div>)}
        </>)}
      </div>
    </div>
  </div>
}

/** Accueil (retour de Kl1600 du 24/11) : toutes les maps du compte, celles du site, chacune avec son projet UEFN ;
 * relier une map à un projet trouvé tout seul (Documents, projets récents d'UEFN, projet ouvert) ou choisi avec
 * « Parcourir… » ; plusieurs projets reliés à la fois. « Créer une map » crée la map dans Forge
 * (#846, #874). */
function Accueil({ invoke, etat, liaison, relire, aller, prendre, retour }: { invoke: Invoke; etat: string; liaison: Liaison; relie: boolean; relire: () => Promise<void>; aller: (s: Cible) => void; prendre: (n: number) => void; retour?: () => void }) {
  const app = useApp()
  const [ouvert, setOuvert] = useState<string | null>(null)
  const [projets, setProjets] = useState<string[]>([])
  const [occupe, setOccupe] = useState<string | null>(null)
  const [msg, setMsg] = useState<{ ok: boolean; texte: string } | null>(null)
  const [choix, setChoix] = useState<Record<number, string>>({})
  const [ouverte, setOuverte] = useState<number | null>(null)
  const bloque = useLancementUefn(etat)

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
      const e = await relierProjet(invoke, mapId, projet)
      setMsg({ ok: true, texte: tr("Relié") + ' : ' + nomDossier(projet) + ' · ' + e })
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
    <ActionsContexte etat={etat} ouvert={ouvert} projetsLus={projetsLus} maps={maps} projetDe={projetDe} ouvrirUefn={ouvrirUefn} occupe={occupe} aller={aller} prendre={prendre} />
    <ForgeAssistant invoke={invoke} liens={liens} etat={etat} />

    <section id="forge-vos-maps" className="stack" style={{ gap: 10 }}>
      <div className="row" style={{ justifyContent: 'space-between', flexWrap: 'wrap', gap: 8 }}>
        <h2 className="forge-h2" style={{ margin: 0 }}>{tr("Vos maps et leurs projets UEFN")}</h2>
        <div className="row" style={{ gap: 8 }}>
          <button className="btn" onClick={() => { chercher(); app.reload(); relire() }}><RefreshCw size={16} strokeWidth={1.5} />{tr("Actualiser")}</button>
          <button className="btn" onClick={() => openCreate({ kind: 'map' })}><Plus size={16} strokeWidth={1.5} />{tr("Créer une map")}</button>
        </div>
      </div>
      <p className="small muted" style={{ margin: 0 }}>{tr("Reliez chaque map à son projet UEFN : Forge cherche les projets dans vos Documents et parmi ceux ouverts récemment dans UEFN.")}</p>
      <div className="forge-maps">
        {maps.length === 0 && <p className="muted" style={{ margin: 0, padding: 14 }}>{tr("Aucune map pour l'instant : « Créer une map », elle apparaîtra ici.")}</p>}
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
              {p && ouvert?.toLowerCase() !== p.toLowerCase() && <button className="btn pri" disabled={occupe === 'uefn' + m.id || !!bloque} title={bloque?.texte} onClick={() => ouvrirUefn(m.id, p)}>{occupe === 'uefn' + m.id ? tr("Ouverture…") : bloque ? bloque.off : tr("Ouvrir dans UEFN")}</button>}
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
      {msg && (refusGratuit({ message: msg.texte }) ? <PasserForgePro message={msg.texte} />
        : <p className="small" style={{ margin: 0, color: msg.ok ? 'var(--text)' : 'var(--red)' }}>{msg.texte}</p>)}
    </section>

    {app.map && <EnCeMoment mapId={app.map.id} />}
  </div>
}

/** Où en est le créateur (#445), dans cet ordre : UEFN fermé (ou aucun projet
 * relié ouvert) ; map ouverte sans aucune tâche (concept à poser) ; tâches restant à faire (développement) ; toutes les
 * tâches faites (prête à publier). */
export type ContexteForge = 'ferme' | 'concept' | 'dev' | 'prete'
export function contexteForge(c: { mapOuverte: boolean; total: number; restantes: number }): ContexteForge {
  if (!c.mapOuverte) return 'ferme'
  if (c.total === 0) return 'concept'
  return c.restantes > 0 ? 'dev' : 'prete'
}

type Action = { titre: string; texte: string; Icon: any; faire: () => void; off?: string }

/** Trois gros boutons en haut de l'Accueil (#445) : quoi faire maintenant, selon le contexte. Ils mènent à ce qui existe
 * déjà : ouvrir UEFN (#402), les écrans de Forge, la tâche conseillée par POP lancée avec son IA (#420), le site. */
function ActionsContexte({ etat, ouvert, projetsLus, maps, projetDe, ouvrirUefn, occupe, aller, prendre, mapId, versMaps: versMapsVue }: {
  etat: string; ouvert: string | null; projetsLus: boolean; maps: { id: number; nom: string; studio: string }[]
  projetDe: (nom: string) => string | undefined; ouvrirUefn: (mapId: number, projet: string) => void; occupe: string | null
  aller: (s: Cible) => void; prendre: (n: number) => void
  /** Accueil d'une map (#537) : les boutons ne parlent que de cette map. */
  mapId?: number
  /** « Ouvrir une map » : par défaut, la liste des maps plus bas ; dans l'Accueil d'une map, le choix du projet. */
  versMaps?: () => void
}) {
  const app = useApp()
  const bloque = useLancementUefn(etat)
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
  const { data: guide, reload: relireGuide } = useLoad<any>(ouverteMap ? `/api/maps/${ouverteMap.id}/guide` : null, [ouverteMap?.id])
  useLive(['tasks', 'plan'], () => { relireTaches(); relireGuide() })
  const total = taches?.length ?? 0
  const restantes = (taches ?? []).filter((t: any) => t.status !== 'done').length
  const ctx = contexteForge({ mapOuverte: !!ouverteMap, total, restantes })
  // Tant que le projet ouvert dans UEFN ou les tâches de sa map ne sont pas lus, on ne devine pas le contexte
  // (sinon « UEFN fermé » s'afficherait quelques secondes alors qu'UEFN est connecté).
  if (codeEtat(etat) === 'connecte' && !projetsLus) return null
  if (ouverteMap && !taches) return null
  const versMaps = versMapsVue ?? (() => document.getElementById('forge-vos-maps')?.scrollIntoView({ behavior: 'smooth' }))
  const suivante = guide?.suggestions?.[0]
  const reprendre: Action = {
    titre: tr("Reprendre là où j'en étais"),
    texte: !cible ? tr("Reliez d'abord une map à son projet UEFN.") : bloque ? bloque.texte : tr("Ouvre {0} dans UEFN.", [cible.nom]),
    Icon: Play, off: !cible ? tr("Aucune map reliée") : bloque ? bloque.off : undefined,
    faire: () => { if (cible) ouvrirUefn(cible.id, projetDe(cible.nom)!) },
  }
  const ouvrir: Action = { titre: tr("Ouvrir une map"), texte: tr("Choisissez une de vos maps et ouvrez-la dans UEFN."), Icon: FolderOpen, faire: versMaps }
  const creer: Action = { titre: tr("Créer une nouvelle map"), texte: tr("Créez la map, puis reliez son projet UEFN ici."), Icon: Plus, faire: () => openCreate({ kind: 'map' }) }
  const m = ouverteMap
  const actions: Action[] = ctx === 'ferme' ? [reprendre, ouvrir, creer]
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
      { titre: tr("Lancer un test à plusieurs"), texte: tr("Scénarios de test joués par des playtesteurs."), Icon: Users, faire: () => aller('tester') },
      { titre: tr("Voir les nouveautés à faire"), texte: tr("Prochaine mise à jour : planifiez la suite."), Icon: CalendarDays, faire: () => ouvrirPOP(`/map/${m!.id}/planifier`) },
    ]
  return <section aria-label={tr("Que faire maintenant")} className="stack" style={{ gap: 10 }}>
    <h2 className="forge-h2" style={{ margin: 0 }}>{m ? tr("Que faire maintenant sur {0}", [m.nom]) : tr("Que faire maintenant")}</h2>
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
  invoke: Invoke; liaison: Liaison; choisir: (mapId: number, nom: string) => void
  /** Absent en mode simple (#1076) : seulement « Ouvrir une map » et « Nouvelle map ». */
  gerer?: () => void
}) {
  const T_OUVRIR = gerer ? tr("Choisir un projet") : tr("Ouvrir une map")
  const T_CREER = gerer ? tr("Créer un nouveau projet") : tr("Nouvelle map")
  const app = useApp()
  const [etape, setEtape] = useState<'choix' | 'projets' | 'creer'>('choix')
  const [nom, setNom] = useState('')
  const admins = (app.me?.studios ?? []).filter(s => ['admin', 'owner'].includes(s.role))
  const [studio, setStudio] = useState<number | null>(null)
  const [cree, setCree] = useState<{ id: number; nom: string } | null>(null)
  const [erreur, setErreur] = useState('')
  const [gratuit, setGratuit] = useState(false)
  const liens = liaison && memeServeur(liaison.serveur, location.origin) ? liaison.liens ?? [] : []
  const relie = (n: string) => liens.some(l => l.map.toLowerCase() === n.toLowerCase())
  // La dernière map travaillée en premier, puis les maps reliées, puis les autres.
  const maps = (app.me?.studios ?? []).filter(s => ['member', 'admin', 'owner'].includes(s.role))
    .flatMap(s => s.maps.map(m => ({ id: m.id, nom: m.name, studio: studioName(s) })))
    .sort((a, b) => Number(b.id === app.map?.id) - Number(a.id === app.map?.id) || Number(relie(b.nom)) - Number(relie(a.nom)) || a.nom.localeCompare(b.nom))
  const prenom = (app.me?.user.name ?? '').split(' ')[0]
  const creer = async (e: React.FormEvent) => {
    e.preventDefault(); setErreur(''); setGratuit(false)
    const sid = studio ?? admins[0]?.id
    if (!sid || !nom.trim()) return
    try {
      const r = await api.post<{ map_id: number }>(`/api/studios/${sid}/maps`, { name: nom.trim() })
      await app.reload(); setCree({ id: r.map_id, nom: nom.trim() })
    } catch (er: any) { setErreur(er.message); setGratuit(refusGratuit(er)) }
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
      <div className={'forge-cta' + (gerer ? '' : ' deux')}>
        {carte(T_OUVRIR, maps.length ? tr("Reprendre une de vos {0} maps.", [maps.length]) : tr("Aucune map pour l'instant."), FolderOpen, () => setEtape('projets'), true)}
        {carte(T_CREER, tr("Une nouvelle map, reliée à UEFN."), Plus, () => setEtape('creer'))}
        {gerer && carte(tr("Gérer mes maps et mon studio"), tr("Le tableau de bord complet de Forge."), Building2, gerer)}
      </div>
    </>}
    {etape === 'projets' && <section className="forge-ouverture-liste stack" style={{ gap: 8 }}>
      <h1 className="forge-h1" style={{ margin: 0 }}>{T_OUVRIR}</h1>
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
      <h1 className="forge-h1" style={{ margin: 0 }}>{T_CREER}</h1>
      {cree ? <>
        <p style={{ margin: 0 }}>{tr("La map « {0} » est créée. Dans UEFN, créez un projet nommé « {0} » : Forge le reliera tout seul.", [cree.nom])}</p>
        <button className="btn pri" style={{ alignSelf: 'flex-start' }} onClick={() => choisir(cree.id, cree.nom)}>{tr("Continuer sur {0}", [cree.nom])}</button>
      </> : admins.length === 0 ? <p className="muted">{tr("Il faut être admin d'un studio pour y créer une map : demandez à un admin du studio.")}</p> : <form className="stack" style={{ gap: 10 }} onSubmit={creer}>
        <label className="stack" style={{ gap: 4 }}><span className="small muted">{tr("Nom de la map (le même que le projet UEFN)")}</span>
          <input className="field" autoFocus value={nom} onChange={e => setNom(e.target.value)} maxLength={60} placeholder="GrassCutter" /></label>
        {admins.length > 1 && <label className="stack" style={{ gap: 4 }}><span className="small muted">{tr("Studio")}</span>
          <select className="field" value={studio ?? admins[0].id} onChange={e => setStudio(Number(e.target.value))}>{admins.map(s => <option key={s.id} value={s.id}>{studioName(s)}</option>)}</select></label>}
        {erreur && (gratuit ? <PasserForgePro message={erreur} /> : <p className="small" style={{ color: 'var(--red)', margin: 0 }}>{erreur}</p>)}
        <button className="btn pri" style={{ alignSelf: 'flex-start' }} disabled={!nom.trim()}>{tr("Créer la map")}</button>
      </form>}
      <button className="linkbtn" style={{ alignSelf: 'flex-start' }} onClick={() => { setEtape('choix'); setCree(null) }}>← {tr("Retour")}</button>
    </section>}
  </main>
}

/** Accueil d'une map (#537, demande de benybens) : seulement la map de travail. Les trois boutons d'action (#445), sa
 * feuille de route (jalons, prochain objectif, rythme) et ses tâches en cours et à faire ; la liste de toutes les maps
 * est dans « Gérer mes maps et mon studio ». */
function AccueilMap({ invoke, etat, liaison, ouvert, projetLu, aller, prendre, envoyerAIA, ouvrirPage, changer, gerer }: {
  invoke: Invoke; etat: string; liaison: Liaison; ouvert: string | null; projetLu: boolean
  aller: (s: Cible) => void; prendre: (n: number) => void; envoyerAIA: (titre: string, consigne: string) => void; ouvrirPage: (id: number | null) => void; changer: () => void; gerer: () => void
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
  const { data: guide, reload: relireGuide } = useLoad<any>(`/api/maps/${m.id}/guide`, [m.id])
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
    {t.status === 'todo' && <button className="btn" onClick={() => prendre(t.number)}>{tr("Prendre")}</button>}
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
    <ActionsContexte etat={etat} ouvert={ouvert} projetsLus={projetLu} maps={maps} projetDe={projetDe} ouvrirUefn={ouvrirUefn} occupe={occupe} aller={aller} prendre={prendre} mapId={m.id} versMaps={changer} />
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

/** Les agents de la map et leur tâche (registre #93), avec « Voir la tâche » sur chaque tâche. */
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
      {a.task && <button className="linkbtn" onClick={() => ouvrirPOP(`/map/${mapId}/taches?q=%23${a.task.number}`)}>{tr("Voir la tâche")}</button>}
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
 * par Forge. Depuis #1113, le bouton est dans la barre de titre, à côté de la version installée (il remplace le
 * bandeau). Une Forge d'avant #79 n'a pas la commande : rien ne s'affiche. */
function MajForge({ invoke }: { invoke: Invoke }) {
  const app = useApp()
  const [maj, setMaj] = useState<{ version: string; notes?: string } | null>(null)
  const [occupe, setOccupe] = useState(false)
  const [erreur, setErreur] = useState('')
  useEffect(() => {
    const verifier = () => invoke<{ version: string; notes?: string } | null>('maj_verifier').then(setMaj).catch(() => {})
    verifier(); const t = setInterval(verifier, 6 * 3600 * 1000)
    // « Vérifier les mises à jour » des Réglages (#437).
    const f = (e: Event) => { setMaj((e as CustomEvent).detail); setErreur('') }
    window.addEventListener('pop-forge-maj', f)
    return () => { clearInterval(t); window.removeEventListener('pop-forge-maj', f) }
  }, [invoke])
  if (!maj) return null
  const installer = async () => {
    // #1200 : Forge redémarre et arrête ses agents en direct : on les nomme avant (ils se reprennent ensuite).
    const vivants: number[] = await invoke<number[]>('direct_actifs').catch(() => []) ?? []
    if (vivants.length) {
      const agents: any[] = app.map?.id ? await api.get<any[]>(`/api/maps/${app.map.id}/agents`).catch(() => []) : []
      const noms = vivants.map(id => {
        const a = agents.find(x => x.id === id)
        if (!a) return tr("un agent d’une autre map")
        return a.task && a.task.status !== 'done' ? tr("{0} (#{1} {2})", [a.name, a.task.number, a.task.title]) : a.name
      })
      if (!await confirmer(tr("Forge va redémarrer et arrêter {0} : {1}.\n\nVous pourrez les reprendre après la mise à jour, avec leur conversation. Mettre à jour maintenant ?",
        [vivants.length > 1 ? tr("{0} agents en cours", [vivants.length]) : tr("1 agent en cours"), noms.join(', ')]))) return
    }
    setOccupe(true); setErreur('')
    try { await invoke('maj_installer') } catch (e: any) { setErreur(String(e)); setOccupe(false) }
  }
  const notes = maj.notes && maj.notes !== 'Nouvelle version de POP Forge.' ? '\n\n' + maj.notes : ''
  return <span className="forge-titlebar-maj" role="status">
    <button className="forge-titlebar-maj-btn" disabled={occupe} onClick={installer}
      title={tr("Nouvelle version de Forge : {0}. Elle s’installe en un clic, puis Forge redémarre.", [maj.version]) + notes}>
      <RefreshCw size={12} strokeWidth={2} className={occupe ? 'spin' : undefined} aria-hidden="true" />
      {occupe ? tr("Mise à jour…") : tr("Mettre à jour vers {0}", [maj.version])}
    </button>
    {erreur && <span className="forge-titlebar-maj-err" title={erreur}>{erreur}</span>}
  </span>
}

/** États et dépannage (#300) : chaque problème de la map avec son action et l'aide en un clic. */
/** Choix du projet UEFN d'une map (#1367), dans le bandeau « Cette map n'est pas reliée à UEFN » : le projet ouvert
 *  dans UEFN d'abord, puis ceux trouvés sur le PC ; « Parcourir… » pour un autre dossier. */
function ChoixProjet({ invoke, mapId, nomMap, liens, fini }: { invoke: Invoke; mapId: number; nomMap: string; liens: { projet: string; map: string }[]; fini: () => Promise<void> }) {
  const app = useApp()
  // Un projet n'a qu'une map (#1372) : celle qui perdrait sa liaison si on choisit `p`. Jamais présélectionné, indiqué
  // dans la liste, et confirmé avant de relier.
  const prisPar = (p: string) => liens.find(l => dossierNormal(l.projet) === dossierNormal(p) && l.map.toLowerCase() !== nomMap.toLowerCase())?.map
  const [confirmer, setConfirmer] = useState(false)
  const [ouvert, setOuvert] = useState<string | null>(null)
  const [projets, setProjets] = useState<string[] | null>(null)
  const [choix, setChoix] = useState('')
  const [occupe, setOccupe] = useState(false)
  useEffect(() => {
    Promise.all([invoke<string | null>('projet_ouvert').catch(() => null), invoke<string[]>('projets').catch(() => [] as string[])]).then(([o, l]) => {
      const liste = [...new Set([...(o ? [o] : []), ...(l ?? [])])]
      setOuvert(o); setProjets(liste)
      const libres = liste.filter(p => !prisPar(p))
      setChoix(c => c || libres.find(p => nomDossier(p).toLowerCase() === nomMap.toLowerCase()) || libres.find(p => p === o) || libres[0] || '')
    })
  }, [invoke, mapId])
  const parcourir = async () => {
    const d = await invoke<string | null>('choisir_dossier').catch(() => null)
    if (d) { setProjets(p => [...new Set([d, ...(p ?? [])])]); setChoix(d); setConfirmer(false) }
  }
  const go = async () => {
    if (!choix) return
    if (prisPar(choix) && !confirmer) { setConfirmer(true); return }
    setOccupe(true)
    try { await relierProjet(invoke, mapId, choix); app.toast(tr("{0} est relié à son projet UEFN.", [nomMap])); await fini() }
    catch (e: any) { app.toast(String(e?.message ?? e), true) } finally { setOccupe(false) }
  }
  const pris = choix ? prisPar(choix) : undefined
  if (projets === null) return <p className="small muted" style={{ margin: '8px 0 0' }}>{tr("Recherche des projets UEFN…")}</p>
  return <div className="row" style={{ gap: 8, flexWrap: 'wrap', marginTop: 10 }}>
    {projets.length > 0 && <Selecteur label={tr("Projet UEFN pour {0}", [nomMap])} placeholder={tr("Choisir le projet UEFN…")} value={choix}
      options={projets.map(p => ({ value: p, label: nomDossier(p) + (p === ouvert ? ' · ' + tr("ouvert dans UEFN") : '') + (prisPar(p) ? ' · ' + tr("déjà relié à {0}", [prisPar(p)]) : '') }))}
      onChange={v => { setChoix(v); setConfirmer(false) }} />}
    {projets.length === 0 && <span className="small muted" style={{ flex: 1 }}>{tr("Aucun projet UEFN trouvé : ouvrez le projet dans UEFN, ou choisissez son dossier.")}</span>}
    <button className="btn" disabled={occupe} onClick={parcourir}>{tr("Parcourir…")}</button>
    {confirmer && pris ? <div className="row" role="alert" style={{ gap: 8, flexWrap: 'wrap', flexBasis: '100%' }}>
      <span className="small" style={{ flex: 1, minWidth: 220 }}>{tr("{0} est déjà relié à la map « {1} », qui perdra sa liaison avec UEFN.", [nomDossier(choix), pris])}</span>
      <button className="btn" disabled={occupe} onClick={() => setConfirmer(false)}>{tr("Annuler")}</button>
      <button className="btn pri" disabled={occupe} onClick={go}>{occupe ? tr("Liaison…") : tr("Relier quand même")}</button>
    </div> : <button className="btn pri" disabled={occupe || !choix} onClick={go}>{occupe ? tr("Liaison…") : tr("Relier")}</button>}
  </div>
}

function Bandeau({ mapId, nomMap, etat, aller, invoke, projet, ailleurs, liens, relire }: { mapId: number; nomMap: string; etat: string; aller: (s: any) => void; invoke: Invoke; projet?: string; ailleurs?: { nom: string; mapId: number | null } | null
  /** Projets déjà reliés et leur map (#1372). */
  liens: { projet: string; map: string }[]
  /** Relit l'état du relais après une liaison (#1367). */
  relire: () => Promise<void> }) {
  const app = useApp()
  // « Relier » (#1367) : le choix du projet s'ouvre dans le bandeau, dans les deux interfaces.
  const [relier, setRelier] = useState(false)
  const [lancement, setLancement] = useState<string | null>(null)
  // « Ouvrir UEFN » (#445, retour de benybens) : UEFN fermé → Forge le lance sur le projet relié de la map (#402).
  const ouvrirUefn = async () => {
    if (!projet) return
    setLancement(tr("Ouverture…"))
    try { setLancement(await lancerUefn(invoke, projet)) } catch (e: any) { setLancement(String(e?.message ?? e)) }
  }
  const bloque = useLancementUefn(etat)
  // UEFN ouvert sur son écran d'accueil (#1376) ou sur un projet non relié (#1379) : rien à lancer, il reste à y ouvrir
  // le projet de la map.
  const autreProjet = codeEtat(etat) === 'autre_projet'
  const sansProjet = autreProjet || codeEtat(etat) === 'sans_projet'
  const { data, reload } = useLoad<any>(`/api/maps/${mapId}/diagnostic`, [mapId, etat])
  const [aide, setAide] = useState<string | null>(null)
  // « Réessayer » (#1019) : un retour visible, « Vérification… » puis le résultat.
  const [verif, setVerif] = useState<string | null>(null)
  const reessayer = async (code: string) => {
    setVerif(code)
    try {
      const d = await api.get<any>(`/api/maps/${mapId}/diagnostic`)
      const encore = (d?.problems ?? []).some((p: any) => p.code === code)
      app.toast(encore ? tr("Vérifié : toujours le même problème.") : tr("Vérifié : c'est réglé."), encore)
      await reload()
    } catch (e: any) { app.toast(String(e?.message ?? e), true) } finally { setVerif(null) }
  }
  useEffect(() => app.subscribe(m => { if (m?.t === 'uefn' || m?.t === 'agent' || m?.t === 'relay') reload() }), [mapId])
  useEffect(() => { const t = setInterval(reload, 30000); return () => clearInterval(t) }, [mapId])
  const pbs: any[] = data?.problems ?? []
  if (!pbs.length) return null
  const agir = (p: any) => {
    if (p.code === 'liaison') setRelier(r => !r)
    else if (p.action === 'accueil') aller('accueil')
    else if (p.action === 'verifier' || p.action === 'construire') aller('verifier')
    else if (p.action === 'agents') aller('agents')
    else if (p.action === 'reessayer') reessayer(p.code)
    else setAide(aide === p.code ? null : p.code)
  }
  return <div className="stack" style={{ gap: 8, marginBottom: 22 }} role="status" aria-label={tr("État de Forge")}>
    {pbs.map((p, i) => <div key={i} className="card" style={{ padding: '10px 14px', borderColor: 'var(--red)' }}>
      <div className="forge-ligne">
        <span className="forge-point" style={{ background: 'var(--red)' }} aria-hidden="true" />
        {/* UEFN ouvert sur une autre map (#538) : on le dit au lieu de « fermé », et on propose de passer à cette map. */}
        <span style={{ flex: 1 }}>{p.code === 'mcp-arrete' && ailleurs && projet ? tr("UEFN est ouvert sur {0}, pas sur {1}.", [ailleurs.nom, nomDossier(projet)])
          // #1019 : le relais voit le processus d'UEFN ; fermé, on le dit tel quel.
          : p.code === 'mcp-arrete' && autreProjet ? projet ? tr("UEFN est ouvert sur un autre projet, non relié : ouvrez {0} dans UEFN.", [nomDossier(projet)]) : tr("UEFN est ouvert sur un autre projet, non relié : ouvrez le projet de cette map dans UEFN.")
          : p.code === 'mcp-arrete' && sansProjet ? projet ? tr("UEFN est ouvert, mais sans projet : double-cliquez sur {0} dans l'accueil d'UEFN.", [nomDossier(projet)]) : tr("UEFN est ouvert, mais sans projet : ouvrez votre projet dans UEFN.")
          : p.code === 'mcp-arrete' && uefnFerme() ? tr("UEFN est fermé.")
          : p.code === 'agent-muet' && p.agent ? tr("{0} ne répond plus depuis plus de 30 min (tâche #{1}).", [nomAgent(p.agent.owner, p.agent.id), p.agent.task])
          : tr(p.title)}</span>
        {/* Agent parti sans libérer sa tâche (#670) : on la libère d'ici, avec une note de reprise. */}
        {p.code === 'agent-muet' && p.agent && <button className="btn pri" onClick={() => api.post(`/api/maps/${mapId}/agents/${p.agent.id}/release`, {}).then(() => { app.toast(tr("Tâche #{0} libérée", [p.agent.task])); reload() }).catch((e: any) => app.toast(e.message, true))}>{tr("Libérer la tâche")}</button>}
        {p.code === 'mcp-arrete' && ailleurs?.mapId && <button className="btn pri" onClick={() => app.setMapId(ailleurs.mapId!)}>{tr("Passer à {0}", [ailleurs.nom])}</button>}
        {p.code === 'mcp-arrete' && projet && !ailleurs && !sansProjet && <button className="btn pri" disabled={lancement === tr("Ouverture…") || !!bloque} title={bloque?.texte} onClick={ouvrirUefn}>{bloque ? bloque.off : tr("Ouvrir UEFN")}</button>}
        {/* Avec « Ouvrir UEFN », pas de « Réessayer » à côté (#1019, retour de benybens) : le bandeau suit UEFN tout seul. */}
        {!(p.code === 'mcp-arrete' && (sansProjet || (projet && !ailleurs))) && <button className="btn" disabled={verif === p.code} onClick={() => agir(p)}>{verif === p.code ? tr("Vérification…") : tr(p.label)}</button>}
        {!(p.code === 'mcp-arrete' && sansProjet) && <button className="linkbtn" onClick={() => setAide(aide === p.code + i ? null : p.code + i)}>{tr("Pourquoi ?")}</button>}
      </div>
      {p.code === 'mcp-arrete' && !sansProjet && (bloque?.texte ?? lancement) && <p className="small" style={{ margin: '8px 0 0' }}>{bloque?.texte ?? lancement}</p>}
      {p.code === 'liaison' && relier && <ChoixProjet key={mapId} invoke={invoke} mapId={mapId} nomMap={nomMap} liens={liens} fini={async () => { setRelier(false); await relire(); reload() }} />}
      {(aide === p.code + i || aide === p.code) && <p className="small" style={{ margin: '8px 0 0' }}>{tr(p.help)}</p>}
    </div>)}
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

/** Barre latérale de Forge (#521), comme celle du site (#493, #506) : titres de catégorie en petites capitales,
 * repliables au clic ; au survol, des points ⋮⋮ à droite d'un onglet ; en les tenant, l'onglet suit la souris dans sa
 * catégorie et les autres s'écartent. Ordre et catégories repliées gardés sur le compte (ui_prefs.forge_nav).
 * #944 : la roue dentée ouvre « Personnaliser le menu » : masquer une catégorie ou un onglet, épingler un onglet (section
 * « Épinglés » en tête de la barre), masquer les titres de section. L'écran ouvert reste affiché même masqué. */
function NavForge({ section, site, aller, badges = {}, perso, fermerPerso }: { section: Section | null; site: string; aller: (s: Section) => void; badges?: Partial<Record<Section, number>>; perso: boolean; fermerPerso: () => void }) {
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
  const bascule = (l: string[] | undefined, x: string) => { const c = l ?? []; return c.includes(x) ? c.filter(y => y !== x) : [...c, x] }
  const titres = !p.sansTitres
  // Sans titres, une catégorie repliée ne pourrait plus se déplier : on l'affiche dépliée.
  const replie = (k: string) => titres && (p.collapsed ?? []).includes(k)
  const plier = (k: string) => garder({ ...p, collapsed: bascule(p.collapsed, k) })
  const masque = (id: string) => (p.masques ?? []).includes(id)
  const catMasquee = (k: string) => (p.categoriesMasquees ?? []).includes(k)
  const [tire, setTire] = useState<string | null>(null)
  const tri = useRef<{ k: string; els: HTMLElement[]; from: number; to: number; y0: number; pas: number; z: number } | null>(null)
  const debut = (e: React.PointerEvent<HTMLElement>, k: string, s: string) => {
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
    // Ordre de la catégorie tel qu'affiché : écrans de Forge par leur nom, écrans du site par adresse sans numéro de map.
    // Les onglets masqués ou épinglés gardent leur place : seuls les onglets affichés changent d'ordre entre eux.
    const vus = [...(listes.current[t.k] ?? [])]
    vus.splice(t.to, 0, ...vus.splice(t.from, 1))
    let i = 0
    const order: Record<string, string[]> = { ...(p.order ?? {}), [t.k]: (complets.current[t.k] ?? []).map(x => vus.includes(x) ? vus[i++] : x) }
    garder({ ...p, order })
  }
  // Écrans du site ouverts dans Forge (#846) mêlés à ceux de Forge dans les mêmes catégories (#884) ; le Dashboard de
  // la map juste sous l'Accueil. « Pages » est la Documentation de Forge. Ordre choisi par le compte (#871) sous la clé
  // de la catégorie, sinon l'ancienne clé « site-<catégorie> » ; puis les onglets absents à leur place d'origine. Une
  // clé inconnue (ancien onglet, comme « verifier ») est ignorée.
  const listes = useRef<Record<string, string[]>>({})
  const complets = useRef<Record<string, string[]>>({})
  const idSite = (chemin: string) => chemin.replace(/\/\d+/g, '')
  type Onglet = { id: string; label: string; Icon: any; on: boolean; href: string; aller: () => void; badge?: number; cadenas?: boolean }
  const site_ = navSite(app)
  const categorie = (k: string): [string, Onglet[]] => {
    const forge = GROUPES.find(g => g[0] === k)
    const duSite = site_.find(g => g[0] === k)
    const bruts: Onglet[] = [
      ...(forge?.[2] ?? []).map(s => { const [, label, Icon] = SECTIONS.find(x => x[0] === s)!; return { id: s, label, Icon, on: section === s, href: '#', aller: () => aller(s), badge: badges[s] } }),
      ...(duSite?.[2] ?? []).map(([chemin, label, Icon]) => {
        const doc = chemin.endsWith('/pages')
        const on = doc ? section === 'documentation' || site.startsWith(chemin) : site === chemin || (!/^\/map\/\d+$/.test(chemin) && site.startsWith(chemin + '/'))
        return { id: idSite(chemin), label, Icon, on, href: '/forge' + chemin, aller: () => { if (doc) aller('documentation'); else navigate('/forge' + chemin) }, cadenas: chemin.startsWith('/analyse') && !app.me?.analyse }
      }),
    ]
    if (!k) return ['', bruts]
    const voulu = p.order?.[k] ?? p.order?.['site-' + k] ?? []
    const choisis = voulu.filter((x, i) => bruts.some(o => o.id === x) && voulu.indexOf(x) === i)
    const items = [...choisis.map(x => bruts.find(o => o.id === x)!), ...bruts.filter(o => !choisis.includes(o.id))]
    complets.current[k] = items.map(o => o.id)
    return [forge?.[1] || duSite?.[1] || '', items]
  }
  const cats = CATEGORIES.map(k => [k, ...categorie(k)] as [string, string, Onglet[]])
  const tous = cats.flatMap(c => c[2])
  // Accueil ne se masque ni ne s'épingle : c'est le point de retour de Forge.
  const fixe = (id: string) => id === 'accueil'
  const epingles = (p.epingles ?? []).filter((x, i, l) => l.indexOf(x) === i && !fixe(x)).map(x => tous.find(o => o.id === x)).filter((o): o is Onglet => !!o && (!masque(o.id) || o.on))
  const visible = (k: string, o: Onglet) => o.on || fixe(o.id) || (!masque(o.id) && !(k && catMasquee(k)))
  const lien = (o: Onglet, k: string, n: number) => <a key={o.id} href={o.href} draggable={false} className={(o.on ? 'on' : '') + (tire === o.id ? ' dragging' : '')} aria-current={o.on ? 'page' : undefined} onClick={e => { e.preventDefault(); o.aller() }}>
    <o.Icon size={20} strokeWidth={1.5} /><span className="lbl">{o.label}</span>
    {o.cadenas && <Lock size={12} className="nav-lock" />}
    {!!o.badge && <span className="nav-badge" title={tr("{0} question(s) en attente", [o.badge])} aria-label={tr("{0} question(s) en attente", [o.badge])}>{o.badge}</span>}
    {k && n > 1 ? <span className="nav-grip" title={tr('Glisser pour déplacer dans la catégorie')} aria-hidden
      onClick={e => { e.preventDefault(); e.stopPropagation() }}
      onPointerDown={e => debut(e, k, o.id)} onPointerMove={bouge} onPointerUp={fin} onPointerCancel={fin}><GripVertical size={14} strokeWidth={1.75} /></span> : null}
  </a>
  return <>
  <nav className="nav" aria-label="Forge">
    {cats.map(([k, titre, tout]) => {
      // #950 : Accueil et Dashboard (catégorie sans titre) d'abord, puis les Épinglés, s'il y en a.
      const sectionEpingles = !k && epingles.length > 0 ? <div key="epingles" className="nav">
        {titres && <div className="navsec lbl">{tr("Épinglés")}</div>}
        {epingles.map(o => lien(o, '', 0))}
      </div> : null
      const items = tout.filter(o => !epingles.includes(o) && visible(k, o))
      if (k) listes.current[k] = items.map(o => o.id)
      if (!items.length) return sectionEpingles
      return <Fragment key={k || 'tete'}><div className={'nav' + (tire && k && tri.current?.k === k ? ' nav-tri' : '')}>
        {titre && titres && <button type="button" className="navsec navsec-btn lbl" aria-expanded={!replie(k)} onClick={() => plier(k)}>{titre}<ChevronDown size={14} className={'navsec-chev' + (replie(k) ? ' off' : '')} /></button>}
        {!(k && replie(k)) && items.map(o => lien(o, k, items.length))}
      </div>{sectionEpingles}</Fragment>
    })}
  </nav>
  {perso && <MenuPerso p={p} cats={cats} fixe={fixe} fermer={fermerPerso}
    titres={() => garder({ ...p, sansTitres: titres ? true : undefined })}
    categorie={k => garder({ ...p, categoriesMasquees: bascule(p.categoriesMasquees, k) })}
    onglet={id => garder({ ...p, masques: bascule(p.masques, id) })}
    epingler={id => garder({ ...p, epingles: bascule(p.epingles, id) })}
    retablir={() => garder({})} />}
  </>
}

/** Interrupteur noir et blanc (#944) : un vrai bouton role="switch". */
function Interrupteur({ on, label, changer, disabled }: { on: boolean; label: string; changer: () => void; disabled?: boolean }) {
  return <button type="button" role="switch" aria-checked={on} aria-label={label} title={label} disabled={disabled} className={'perso-switch' + (on ? ' on' : '')} onClick={changer}><span aria-hidden="true" /></button>
}

/** Mini-fenêtre « Personnaliser le menu » (#944), à droite de la barre latérale, sous la roue dentée. Échap ou un clic
 * dehors la ferme. */
function MenuPerso({ p, cats, fixe, fermer, titres, categorie, onglet, epingler, retablir }: {
  p: NavForge; cats: [string, string, { id: string; label: string; Icon: any }[]][]; fixe: (id: string) => boolean; fermer: () => void
  titres: () => void; categorie: (k: string) => void; onglet: (id: string) => void; epingler: (id: string) => void; retablir: () => void
}) {
  const ref = useRef<HTMLDivElement>(null)
  const [place, setPlace] = useState<React.CSSProperties>({ visibility: 'hidden' })
  useLayoutEffect(() => {
    const b = document.querySelector('.forge-perso-btn'), side = b?.closest('.side')
    if (!b || !side) return
    const r = cssRect(b), sr = cssRect(side)
    const top = Math.max(8, r.top - 6)
    setPlace({ left: sr.right + 8, top, maxHeight: window.innerHeight / r.k - top - 8 })
    // Le focus va au premier interrupteur une fois la fenêtre placée (cachée, elle ne peut pas le prendre).
    requestAnimationFrame(() => ref.current?.querySelector<HTMLElement>('button')?.focus())
  }, [])
  useEffect(() => {
    const dehors = (e: MouseEvent) => { const t = e.target as Element; if (!ref.current?.contains(t) && !t.closest?.('.forge-perso-btn')) fermer() }
    const touche = (e: KeyboardEvent) => { if (e.key === 'Escape') { e.stopPropagation(); fermer(); document.querySelector<HTMLElement>('.forge-perso-btn')?.focus() } }
    document.addEventListener('mousedown', dehors); document.addEventListener('keydown', touche)
    return () => { document.removeEventListener('mousedown', dehors); document.removeEventListener('keydown', touche) }
  }, [fermer])
  const masques = p.masques ?? [], cm = p.categoriesMasquees ?? [], ep = p.epingles ?? []
  return <div ref={ref} className="forge-perso" role="dialog" aria-label={tr("Personnaliser le menu")} style={place}>
    <div className="perso-tete">
      <b>{tr("Personnaliser le menu")}</b>
      <span>{tr("Épinglez vos pages du quotidien, masquez les autres.")}</span>
    </div>
    <div className="perso-liste">
      <div className="perso-ligne"><LayoutList size={18} strokeWidth={1.5} /><span>{tr("Titres de section")}</span><Interrupteur on={!p.sansTitres} label={tr("Afficher les titres de section")} changer={titres} /></div>
    </div>
    <div className="perso-liste perso-defile">
      {cats.map(([k, titre, items]) => !items.length ? null : <div key={k || 'tete'} role="group" aria-label={titre || tr("Accueil")}>
        {titre && <div className="perso-ligne perso-cat"><span>{titre}</span><Interrupteur on={!cm.includes(k)} label={tr("Afficher la catégorie {0}", [titre])} changer={() => categorie(k)} /></div>}
        {items.map(o => {
          const epingle = ep.includes(o.id), off = masques.includes(o.id) || (!!k && cm.includes(k))
          return <div key={o.id} className={'perso-ligne' + (off ? ' off' : '')}>
            <o.Icon size={18} strokeWidth={1.5} /><span>{o.label}</span>
            {!fixe(o.id) && <button type="button" className={'perso-pin' + (epingle ? ' on' : '')} aria-pressed={epingle} aria-label={epingle ? tr("Désépingler {0}", [o.label]) : tr("Épingler {0}", [o.label])} title={epingle ? tr("Désépingler") : tr("Épingler")} onClick={() => epingler(o.id)}>{epingle ? <Pinned size={16} strokeWidth={1.5} /> : <Pin size={16} strokeWidth={1.5} />}</button>}
            <Interrupteur on={fixe(o.id) || !masques.includes(o.id)} disabled={fixe(o.id)} label={tr("Afficher {0}", [o.label])} changer={() => onglet(o.id)} />
          </div>
        })}
      </div>)}
    </div>
    <button type="button" className="perso-retablir" onClick={retablir}><History size={16} strokeWidth={1.5} />{tr("Rétablir le menu d'origine")}</button>
  </div>
}
