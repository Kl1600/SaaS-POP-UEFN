import { useEffect, useRef, useState } from 'react'
import { ago, api } from '../api'
import { useApp, useLive, useLoad } from '../state'
import { tr } from '../i18n/t'
import { Selecteur } from './Selecteur'
import { CarteQuestion, useQuestionsIA } from './QuestionsIA'
import { Check, Copy, ExternalLink, Plus, X } from '../icons'
import { ConnectAiButton, promptText, useAccountAI } from './ConnectAI'

// Écran Agents de Forge (#94) : les IA connectées à la map, leur tâche et son étape, leur résumé en français (#321),
// leur journal d'appels MCP en direct ; attribuer une tâche, passer en lecture seule ou couper un agent.
const ETAPES: Record<string, string> = { ecrit: tr("écrit"), compile: tr("compilé"), teste: tr("testé"), relu: tr("relu") }
const MODES: [string, string][] = [['write', tr("Agit")], ['read', tr("Lecture seule")], ['off', tr("Coupé")]]
const ROLES: Record<string, string> = { orchestrateur: tr("Orchestrateur"), codeur_verse: tr("Codeur Verse"), level_designer: tr("Level designer"), ui: tr("Interface"), testeur: tr("Testeur"), relecteur: tr("Relecteur"), analyste: tr("Analyste") }
/** Nom de l'IA, sans le nom technique de sa clé (#481) : Claude, Codex, ChatGPT, Cursor. */
export function famille(a: { kind?: string; name?: string }): string {
  const t = `${a.kind ?? ''} ${a.name ?? ''}`.toLowerCase()
  return t.includes('claude') ? 'Claude' : t.includes('codex') ? 'Codex' : t.includes('chatgpt') || t.includes('openai') ? 'ChatGPT' : t.includes('cursor') ? 'Cursor' : (a.name ?? 'IA')
}
const actif = (d?: string | null) => !!d && Date.now() - new Date(d.replace(' ', 'T') + 'Z').getTime() < 5 * 60 * 1000

type Invoke = (cmd: string, args?: Record<string, unknown>) => Promise<any>

/** Terminaux ouverts sur la page Agents (#451), retenus par map sur ce PC ; `null` = jamais choisi (tous ouverts). */
const cleOuverts = (mapId: number) => `pop-forge-terminaux-${mapId}`
const lireOuverts = (mapId: number): number[] | null => { try { const v = JSON.parse(localStorage.getItem(cleOuverts(mapId)) ?? 'null'); return Array.isArray(v) ? v : null } catch { return null } }
const garderOuverts = (mapId: number, v: number[]) => { try { localStorage.setItem(cleOuverts(mapId), JSON.stringify(v)) } catch { /* stockage indisponible */ } }

/** Grille qui remplit la page : 1 = plein, 2 = moitiés, 3-4 = quarts, au-delà colonnes × lignes. */
export function grille(n: number): { cols: number; rows: number } {
  if (n <= 1) return { cols: 1, rows: 1 }
  if (n === 2) return { cols: 2, rows: 1 }
  const cols = Math.ceil(Math.sqrt(n))
  return { cols, rows: Math.ceil(n / cols) }
}

/** Consigne envoyée à l'IA quand on clique sur « Prendre » (#570), la même que celle des agents lancés par Forge. */
export const consigneTache = (map: string, t: { number: number; title: string }) =>
  tr("Tu travailles sur POP, map {0}. Prends la tâche #{1} ({2}) : lis-la avec get_task, passe-la en cours, avance en notant ta progression avec save_progress, puis termine-la. Réponds en français.", [map, t.number, t.title])

/** Ouvre Claude Code en direct sur le PC (#466, #501) avec sa clé d'agent de Forge ; renvoie l'agent. */
async function ouvrirClaudeDirect(mapId: number, map: string, invoke: Invoke): Promise<number> {
  const cle = await api.post<{ id: number; token: string }>('/api/me/tokens', { name: 'Claude', kind: 'claude_code', scope: 'write', map: mapId, forge: true })
  try { await invoke('direct_ouvrir', { outil: 'claude_code', token: cle.token, map, agent: cle.id }); return cle.id }
  catch (e) { await api.del(`/api/tokens/${cle.id}`).catch(() => {}); throw e }
}

/** Par défaut, un terminal par IA connectée (#481) : la plus récemment active de chaque famille (Claude, Codex…). */
const idsParDefaut = (agents: any[]) => agents.filter(a => a.last_used && !a.forge)
  .sort((x, y) => String(y.last_used).localeCompare(String(x.last_used)))
  .filter((a, i, l) => l.findIndex(b => famille(b) === famille(a)) === i).map(a => a.id)

type Depart = { etat: 'cours' | 'ok' | 'attente' | 'aucune' | 'erreur'; texte: string }

/** `demande` change à chaque clic sur « Prendre » (#570) : l'IA démarre la tâche `tache` sans autre clic. */
export function ForgeAgents({ mapId, tache, demande, invoke }: { mapId: number; tache?: number | null; demande?: number; invoke?: Invoke }) {
  const app = useApp()
  const { data, reload } = useLoad<any[]>(`/api/maps/${mapId}/agents`, [mapId])
  const { data: res, reload: relireRes } = useLoad<any>(`/api/maps/${mapId}/resumes`, [mapId])
  const { data: taches, reload: relireTaches } = useLoad<any>(`/api/maps/${mapId}/tasks`, [mapId])
  const tout = () => { reload(); relireRes() }
  useLive(['ai', 'agents', 'fil'], tout)
  useLive(['tasks'], () => { reload(); relireTaches() })
  // Chaque appel d'outil d'un agent arrive sur le WebSocket de la map (#298) : l'écran suit en direct.
  useEffect(() => app.subscribe(m => { if (m?.t === 'agent') tout() }), [mapId])
  const [choisis, setChoisis] = useState<number[] | null>(() => lireOuverts(mapId))
  // Terminaux en direct (#466) : agents dont Forge fait tourner l'outil.
  const [directs, setDirects] = useState<number[]>([])
  const relireDirects = () => { invoke?.('direct_actifs').then((l: number[]) => setDirects(l ?? [])).catch(() => setDirects([])) }
  useEffect(() => { relireDirects(); const t = setInterval(relireDirects, 3000); return () => clearInterval(t) }, [invoke])
  useEffect(() => setChoisis(lireOuverts(mapId)), [mapId])
  // IA connectées au compte (#600) : « + Terminal » en crée un nouvel agent ; sans IA, on propose d'en connecter une.
  const ia = useAccountAI(false)
  const [connecter, setConnecter] = useState(false)
  useEffect(() => { if (connecter && ia.live.length) setConnecter(false) }, [connecter, ia.live.length])
  // Clé d'un agent qui attend sa connexion : montrée une seule fois, dans son terminal (jamais gardée ailleurs).
  const [cles, setCles] = useState<Record<number, string>>({})
  // Un agent en attente passe en direct à son premier appel : on relit la liste tant qu'il y en a un.
  const attente = (data ?? []).some(a => !a.last_used && !a.forge && (choisis ?? []).includes(a.id))
  useEffect(() => { if (!attente) return; const t = setInterval(reload, 3000); return () => clearInterval(t) }, [attente])
  const nouvelAgent = async (nom: string, kind: string) => {
    const n = (data ?? []).filter(a => famille(a) === nom).length + 1
    const r = await api.post<{ id: number; token: string }>('/api/me/tokens', { name: tr("{0} · agent {1}", [nom, n]), kind, scope: 'write', map: mapId })
    setCles(c => ({ ...c, [r.id]: r.token }))
    const v = [...(choisis ?? idsParDefaut(data ?? [])), r.id]
    setChoisis(v); garderOuverts(mapId, v); reload()
  }
  const liste: any[] = Array.isArray(taches) ? taches : taches?.tasks ?? []
  const ouvertes = liste.filter(t => t.status !== 'done')
  const agir = async (f: () => Promise<any>, ok: string) => { try { const r = await f(); app.toast(r?.message ?? ok); reload(); relireTaches() } catch (e: any) { app.toast(e.message, true) } }
  // Tâche ouverte depuis le site (« Ouvrir dans Forge », #297) : montrée par l'agent qui l'a prise, s'il y en a un.
  const cible = tache ? liste.find(t => t.number === tache) : null
  const porteur = cible ? data?.find(a => a.task?.number === tache) ?? data?.find(a => a.attribuees?.some((x: any) => x.number === tache)) : null
  const [depart, setDepart] = useState<Depart | null>(null)
  const { enAttente: questions, peut: peutRepondre } = useQuestionsIA(mapId)
  const traitee = useRef<number | undefined>(undefined)
  useEffect(() => { setDepart(null) }, [tache])
  useEffect(() => {
    if (!demande || traitee.current === demande || !data || !cible || !app.canEdit) return
    traitee.current = demande
    demarrer(cible, data)
  }, [demande, data, cible?.id])
  // « Prendre » (#570) : un terminal Claude en direct déjà ouvert reçoit la consigne ; sinon Forge en ouvre un si Claude
  // Code est installé ; sinon la tâche est confiée à l'IA connectée la plus récente, qui lit ses messages à sa prochaine action.
  const demarrer = async (t: any, agents: any[]) => {
    if (t.status === 'done') return
    const deja = agents.find(a => a.task?.number === t.number) ?? agents.find(a => a.attribuees?.some((x: any) => x.number === t.number))
    if (deja) { montrer(deja.id, famille(deja)); setDepart({ etat: 'ok', texte: tr("Déjà prise par {0} : son terminal est ci-dessous.", [deja.name]) }); return }
    const consigne = consigneTache(app.map?.name ?? '', t)
    setDepart({ etat: 'cours', texte: tr("Démarrage de l'IA…") })
    try {
      const vivants: number[] = invoke ? await invoke('direct_actifs').catch(() => []) ?? [] : []
      let id: number | undefined = agents.find(a => vivants.includes(a.id))?.id
      if (!id && invoke) {
        const outils: any[] = await invoke('outils_ia').catch(() => []) ?? []
        if (outils.find(o => o.id === 'claude_code' && o.lancable)) id = await ouvrirClaudeDirect(mapId, app.map?.name ?? '', invoke)
      }
      if (id && invoke) {
        await api.post(`/api/maps/${mapId}/agents/${id}/assign`, { number: t.number }).catch(() => {})
        await invoke('direct_ecrire', { agent: id, texte: consigne })
        relireDirects(); montrer(id); reload(); relireTaches()
        setDepart({ etat: 'ok', texte: tr("Claude a commencé la tâche #{0}. Vous pouvez lui écrire dans son terminal.", [t.number]) })
        return
      }
      const ia = agents.filter(a => a.last_used && !a.forge).sort((x, y) => String(y.last_used).localeCompare(String(x.last_used)))[0]
      if (ia) {
        await api.post(`/api/maps/${mapId}/agents/${ia.id}/assign`, { number: t.number })
        await api.post(`/api/maps/${mapId}/agents/${ia.id}/messages`, { body: consigne })
        montrer(ia.id, famille(ia)); reload(); relireTaches()
        setDepart({ etat: 'attente', texte: tr("Tâche confiée à {0} : il la commencera à sa prochaine action. Pour qu'une IA démarre tout de suite, installez Claude Code sur ce PC.", [ia.name]) })
        return
      }
      setDepart({ etat: 'aucune', texte: tr("Aucune IA connectée à cette map : connectez-en une pour qu'elle prenne la tâche.") })
    } catch (e: any) { setDepart({ etat: 'erreur', texte: String(e?.message ?? e) }) }
  }
  // Montre le terminal de l'agent `id` (IA `fam`), à la place des autres terminaux de la même IA.
  const montrer = (id: number, fam = 'Claude') => {
    const l = data ?? []
    const v = [...(choisis ?? idsParDefaut(l)).filter(x => x !== id && famille(l.find(y => y.id === x) ?? {}) !== fam), id]
    setChoisis(v); garderOuverts(mapId, v)
  }
  if (!data) return null
  // Par défaut, un terminal par IA (#481) : la plus récemment active de chaque famille (Claude, Codex…).
  const ids = (choisis ?? idsParDefaut(data)).filter(id => !data.find(a => a.id === id)?.forge || directs.includes(id))
  // L'agent de la tâche ouverte depuis le site est toujours affiché.
  const affiches = data.filter(a => ids.includes(a.id) || a.id === porteur?.id)
  const changer = (v: number[]) => { setChoisis(v); garderOuverts(mapId, v) }
  const ouvrir = (id: number) => changer([...affiches.map(a => a.id).filter(x => x !== id), id])
  const fermer = (id: number) => changer(affiches.map(a => a.id).filter(x => x !== id))

  const { cols, rows } = grille(affiches.length)
  const sansTerminal = questions.filter(q => !affiches.some(a => a.id === q.agent_id))
  return <div className="term-page">
    <div className="term-haut">
      {app.canEdit && <PlusTerminal mapId={mapId} invoke={invoke} lance={id => { relireDirects(); changer([...affiches.map(a => a.id), id]); reload() }} nouvelAgent={nouvelAgent} iaCompte={ia.live} demanderConnexion={() => setConnecter(true)} />}
      <h1 className="forge-h1" style={{ margin: 0, fontSize: 20 }}>{tr("Agents")}</h1>
      {res?.equipe?.phrase && <span className="muted small">{res.equipe.phrase}</span>}
      <div style={{ flex: 1 }} />
      {data.length > 1 && <Equipe mapId={mapId} />}
    </div>
    {connecter && <div className="card stack" style={{ gap: 10 }}>
      <div className="row" style={{ justifyContent: 'space-between' }}><b style={{ fontWeight: 500 }}>{tr("Connectez une IA pour créer vos agents")}</b><button className="iconbtn" aria-label={tr("Fermer")} onClick={() => setConnecter(false)}><X size={16} /></button></div>
      <ConnectAiButton />
    </div>}
    {sansTerminal.length > 0 && <div className="card stack" style={{ gap: 10 }} aria-label={tr("Questions de vos IA")}>
      {sansTerminal.map(q => <CarteQuestion key={q.id} mapId={mapId} q={q} peut={peutRepondre} avecAgent
        apres={rep => { if (q.agent_id) api.post(`/api/maps/${mapId}/agents/${q.agent_id}/messages`, { body: tr("Réponse à ta question n° {0} (« {1} ») : {2}", [q.id, q.question, rep]) }).catch(() => {}) }} />)}
    </div>}
    {tache && <div className="card forge-tache" role="status">
      <b style={{ fontWeight: 500 }}>{tr("Tâche #{0}", [tache])}{cible ? ' · ' + cible.title : ''}</b>
      <div className={depart?.etat === 'erreur' ? 'err' : 'muted'} style={{ fontSize: 13.5 }} role={depart?.etat === 'erreur' ? 'alert' : undefined}>{!cible ? (taches ? tr("Tâche introuvable sur cette map.") : tr("Chargement…"))
        : depart ? depart.texte
        : porteur ? tr("Prise par {0} : son terminal est ci-dessous.", [porteur.name])
        : cible.status === 'done' ? tr("Cette tâche est terminée.") : tr("Aucun agent ne l'a prise : attribuez-la à un agent ci-dessous.")}</div>
      {cible && cible.status !== 'done' && !porteur && app.canEdit && (!depart || depart.etat === 'aucune' || depart.etat === 'erreur') && <div className="row" style={{ gap: 8, marginTop: 8 }}>
        {depart?.etat === 'aucune'
          ? <a className="btn pri" href="/parametres?onglet=ia">{tr("Connecter une IA")}</a>
          : <button className="btn pri" onClick={() => demarrer(cible, data)}>{tr("Lancer l'IA sur cette tâche")}</button>}
      </div>}
    </div>}
    {!data.length ? <p className="muted">{tr("Aucune IA connectée à cette map. Connectez votre IA (Claude Code, Codex, Cursor…) depuis POP : IA connectées, ou lancez-en une avec « + Terminal ».")}</p>
      : !affiches.length ? <p className="muted">{tr("Aucun terminal ouvert : « + Terminal » en ouvre un.")}</p>
      : <div className="term-grille" style={{ gridTemplateColumns: `repeat(${cols}, minmax(0, 1fr))`, gridTemplateRows: `repeat(${rows}, minmax(0, 1fr))` }}>
        {affiches.map((a, i) => <Fenetre key={a.id} mapId={mapId} a={a} phrase={res?.agents?.find((x: any) => x.id === a.id)?.phrase}
          cible={porteur?.id === a.id} ouvertes={ouvertes} agir={agir}
          // 3 terminaux : le dernier prend toute la largeur du bas.
          style={affiches.length === 3 && i === 2 ? { gridColumn: '1 / -1' } : undefined}
          direct={invoke && directs.includes(a.id) ? invoke : undefined}
          cle={cles[a.id]}
          fermer={() => {
            // Un agent jamais connecté n'existe que par sa clé : fermer son terminal la retire (#600).
            if (!a.last_used && !a.forge && !directs.includes(a.id)) api.del(`/api/tokens/${a.id}`).then(reload).catch(() => {})
            if (invoke && directs.includes(a.id)) {
              if (!confirm(tr("Fermer ce terminal arrête {0}. Continuer ?", [a.name]))) return
              // Le terminal fermé, sa clé d'agent de Forge est retirée (#487).
              invoke('direct_fermer', { agent: a.id }).finally(() => { relireDirects(); if (a.forge) api.del(`/api/tokens/${a.id}`).then(reload).catch(() => {}) })
            }
            fermer(a.id)
          }}
          aPart={invoke ? () => invoke('fenetre_terminal', { map: mapId, agent: a.id, titre: a.name }).catch(() => app.toast(tr("Mettez Forge à jour (pop-uefn.com/forge) pour ouvrir un terminal dans une fenêtre à part."), true)) : () => window.open(`/forge/terminal?map=${mapId}&agent=${a.id}`, '_blank')} />)}
      </div>}
  </div>
}

/** Nouvel agent pas encore connecté (#600) : le prompt à coller dans l'IA, avec l'adresse MCP et la clé de cet agent.
 * Dès son premier appel à POP avec cette clé, le terminal passe en direct ; écrire dans le terminal, c'est lui écrire. */
function AttenteAgent({ a, cle }: { a: any; cle?: string }) {
  const app = useApp()
  const [copie, setCopie] = useState(false)
  const texte = cle ? promptText(`${location.origin}/mcp`, cle, { nom: `pop-agent-${a.id}`, map: app.map?.name ?? '' }) : ''
  const copier = async () => { try { await navigator.clipboard.writeText(texte); setCopie(true) } catch { app.toast(tr("Copie impossible : sélectionnez le texte."), true) } }
  return <div className="term-corps term-attente">
    <div className="term-l term-doux">{tr("{0} attend sa connexion à POP.", [a.name])}</div>
    {cle ? <>
      <div className="term-l">{tr("Collez ce prompt dans une nouvelle session de {0} : elle se connecte à POP avec la clé de cet agent, puis lit ce que vous écrivez ici.", [famille(a)])}</div>
      <pre className="term-prompt">{texte}</pre>
      <div className="row" style={{ gap: 8 }}><button className="btn pri" onClick={copier}>{copie ? <><Check size={15} />{tr("Prompt copié")}</> : <><Copy size={15} />{tr("Copier le prompt")}</>}</button><span className="small muted">{tr("La clé ne sera plus affichée.")}</span></div>
    </> : <div className="term-l">{tr("La clé de cet agent n’est plus affichée : fermez ce terminal et créez un nouvel agent avec « + Terminal ».")}</div>}
  </div>
}

/** Un terminal de la grille : barre (nom, rôle, modes, fenêtre à part, fermer), terminal, attribution. */
export function Fenetre({ mapId, a, phrase, cible, ouvertes, agir, fermer, aPart, style, direct, cle }: { mapId: number; a: any; phrase?: string; cible?: boolean; ouvertes: any[]; agir: (f: () => Promise<any>, ok: string) => void; fermer?: () => void; aPart?: () => void; style?: React.CSSProperties; direct?: Invoke; cle?: string }) {
  const app = useApp()
  const mode = a.scope === 'off' ? 'off' : a.scope === 'read' ? 'read' : 'write'
  // Questions à boutons de cet agent (#590), au-dessus de son terminal ; le dernier message écrit est proposé comme réponse.
  const { enAttente, peut } = useQuestionsIA(mapId)
  const questions = enAttente.filter(q => q.agent_id === a.id)
  const [dernier, setDernier] = useState('')
  // La réponse part aussi à l'agent : dans son terminal en direct, sinon en message POP (read_messages).
  const transmettre = (q: { id: number; question: string }, rep: string) => {
    const texte = tr("Réponse à ta question n° {0} (« {1} ») : {2}", [q.id, q.question, rep])
    const envoi = direct ? direct('direct_ecrire', { agent: a.id, texte }) : api.post(`/api/maps/${mapId}/agents/${a.id}/messages`, { body: texte })
    Promise.resolve(envoi).catch(() => {})
    setDernier('')
  }
  return <div id={`agent-${a.id}`} className={'term' + (cible ? ' forge-cible' : '')} style={style}>
    <div className="term-barre">
      <span className="forge-point" style={{ background: mode === 'off' ? 'var(--red)' : actif(a.last_used) ? 'var(--tg)' : '#6b6b6b' }} aria-hidden="true" />
      <b title={a.name}>{/ · agent \d+$/.test(a.name ?? '') ? a.name : famille(a)}</b>
      {direct && <span className="term-direct">{tr("en direct")}</span>}
      <span className="term-doux term-coupe">{[a.orchestrator ? tr("Orchestrateur") : a.role === 'relecteur' ? ROLES.relecteur : null, a.owner].filter(Boolean).join(' · ')}{a.last_used ? ' · ' + tr("dernier appel {0}", [ago(a.last_used)]) : ''}</span>
      <div style={{ flex: 1 }} />
      <div className="term-modes" role="group" aria-label={tr("Mode de l’agent {0}", [a.name])}>
        {MODES.map(([k, l]) => <button key={k} className={mode === k ? 'on' : ''} disabled={!app.canEdit}
          onClick={() => mode !== k && (k !== 'off' || confirm(tr("Couper « {0} » ? Il ne pourra plus rien faire tant qu’un humain ne l’aura pas réactivé.", [a.name]))) && agir(() => api.post(`/api/maps/${mapId}/agents/${a.id}/mode`, { mode: k }), tr("Mode changé"))}>{l}</button>)}
      </div>
      {aPart && <button className="term-bouton" title={tr("Ouvrir dans une fenêtre à part")} aria-label={tr("Ouvrir {0} dans une fenêtre à part", [a.name])} onClick={aPart}><ExternalLink size={14} /></button>}
      {fermer && <button className="term-bouton" title={tr("Fermer le terminal (l’agent continue)")} aria-label={tr("Fermer le terminal de {0}", [a.name])} onClick={fermer}><X size={14} /></button>}
    </div>
    {questions.map(q => <CarteQuestion key={q.id} mapId={mapId} q={q} peut={peut} suggestion={dernier} apres={rep => transmettre(q, rep)} />)}
    {direct ? <TerminalDirect a={a} invoke={direct} onEnvoi={setDernier} /> : !a.last_used && !a.forge ? <AttenteAgent a={a} cle={cle} /> : <Terminal mapId={mapId} a={a} phrase={phrase} onEnvoi={setDernier} />}
    {app.canEdit && <div className="term-pied">
      <Selecteur label={tr("Attribuer une tâche à {0}", [a.name])} placeholder={tr("Attribuer une tâche…")}
        options={ouvertes.map(t => ({ value: String(t.number), label: `#${t.number} ${t.title}` }))}
        onChange={v => agir(() => api.post(`/api/maps/${mapId}/agents/${a.id}/assign`, { number: Number(v) }), tr("Tâche attribuée"))} />
    </div>}
  </div>
}

/** Mini-terminal d'un agent (#432), au style de Claude Code : sa tâche, ses appels d'outils (⏺ outil, ⎿ détail) et
 * la discussion (#381), en direct ; l'invite « › » écrit à l'agent, qui lit avec read_messages et répond avec
 * send_message. */
export function Terminal({ mapId, a, phrase, onEnvoi }: { mapId: number; a: any; phrase?: string; onEnvoi?: (t: string) => void }) {
  const app = useApp()
  const { data: appels, reload: relireAppels } = useLoad<any[]>(`/api/maps/${mapId}/agents/activity?agent=${a.id}`, [mapId, a.id])
  const { data: msgs, reload: relireMsgs } = useLoad<any[]>(`/api/maps/${mapId}/agents/${a.id}/messages`, [mapId, a.id])
  useEffect(() => app.subscribe(m => { if (m?.t === 'agent') relireAppels() }), [mapId, a.id])
  useLive(['messages'], relireMsgs)
  const [texte, setTexte] = useState('')
  const corps = useRef<HTMLDivElement>(null)
  // Une seule chronologie, du plus ancien au plus récent : appels et messages.
  const lignes: { at: string; k: string; appel?: any; msg?: any }[] = [
    // L'activité arrive du plus récent au plus ancien : on la remet dans l'ordre d'un terminal.
    ...(appels ?? []).slice(0, 30).reverse().map(c => ({ at: c.at, k: 'c' + c.id, appel: c })),
    ...(msgs ?? []).slice(-30).map(m => ({ at: m.at, k: 'm' + m.id, msg: m })),
  ].map((l, i) => ({ ...l, i })).sort((x, y) => String(x.at).localeCompare(String(y.at)) || x.i - y.i)
  useEffect(() => { const c = corps.current; if (c) c.scrollTop = c.scrollHeight }, [lignes.length])
  const envoyer = async (e: React.FormEvent) => {
    e.preventDefault()
    if (!texte.trim()) return
    try { await api.post(`/api/maps/${mapId}/agents/${a.id}/messages`, { body: texte }); onEnvoi?.(texte.trim()); setTexte(''); relireMsgs() } catch (er: any) { app.toast(er.message, true) }
  }
  return <>
    <div className="term-corps" ref={corps} role="log" aria-label={tr("Terminal de {0}", [a.name])}>
      <div className="term-l"><span className="term-etoile">✻</span> {a.task
        ? <>{tr("Tâche #{0}", [a.task.number])} · {a.task.title}{a.task.step ? <span className="term-doux"> · {ETAPES[a.task.step] ?? a.task.step}</span> : null}</>
        : <span className="term-doux">{tr("Pas de tâche réservée")}</span>}</div>
      {a.attribuees?.length > 0 && <div className="term-l term-doux">  {tr("Attribuée(s), pas encore prise(s) : {0}", [a.attribuees.map((x: any) => `#${x.number} ${x.title}`).join(', ')])}</div>}
      {phrase && <div className="term-l term-doux">  {phrase}</div>}
      {appels && msgs && lignes.length === 0 && <div className="term-l term-doux">{tr("Aucune activité pour l’instant. Écrivez-lui ci-dessous.")}</div>}
      {lignes.map(l => l.appel
        ? <div key={l.k} className="term-l">
            <span className={l.appel.ok ? 'term-ok' : 'term-ko'} aria-label={l.appel.ok ? tr("réussi") : tr("en erreur")}>⏺</span> <b>{l.appel.tool}</b>{l.appel.task ? <span className="term-doux"> #{l.appel.task}</span> : null}<span className="term-doux"> · {ago(l.appel.at)}</span>
            {l.appel.detail && <div className="term-l term-doux">  ⎿  {l.appel.detail}</div>}
          </div>
        : l.msg.from === 'ia'
          ? <div key={l.k} className="term-l"><span className="term-ia">⏺</span> {l.msg.body}<span className="term-doux"> · {ago(l.msg.at)}</span></div>
          : <div key={l.k} className="term-l term-moi">› {l.msg.body}<span className="term-doux"> · {l.msg.team ? tr("à toute l’équipe") + ' · ' : ''}{l.msg.read ? tr("lu") : tr("pas encore lu")}</span></div>)}
    </div>
    <form className="term-invite" onSubmit={envoyer}>
      <span aria-hidden="true">›</span>
      <input value={texte} maxLength={4000} onChange={e => setTexte(e.target.value)} placeholder={tr("Écrire à {0}…", [a.name])} aria-label={tr("Message à {0}", [a.name])} disabled={!app.canEdit} />
    </form>
  </>
}

/** Message de Claude Code quand il n'est connecté à aucun compte Claude (#483). */
const PAS_CONNECTE = /not logged in|please run \/login|invalid api key|authentication/i

/** Une ligne du flux JSON de Claude Code, en ligne de terminal (#466). */
function ligneDirecte(l: string, i: number): React.ReactNode {
  let v: any
  try { v = JSON.parse(l) } catch { return <div key={i} className="term-l term-doux">{l}</div> }
  const court = (x: any, n = 160) => { const t = typeof x === 'string' ? x : JSON.stringify(x); return t.length > n ? t.slice(0, n) + '…' : t }
  switch (v.type) {
    case 'moi': return <div key={i} className="term-l term-moi">› {v.text}</div>
    case 'erreur': return <div key={i} className="term-l term-ko">{v.text}</div>
    case 'fin': return <div key={i} className="term-l term-doux"><span className="term-etoile">✻</span> {tr("Claude s’est arrêté.")}</div>
    case 'system': return v.subtype === 'init' ? <div key={i} className="term-l term-doux"><span className="term-etoile">✻</span> {tr("Claude prêt")}{v.model ? ` · ${v.model}` : ''}</div> : null
    case 'assistant': return <div key={i}>{(v.message?.content ?? []).map((c: any, j: number) => c.type === 'text'
      ? <div key={j} className={'term-l' + (PAS_CONNECTE.test(c.text) ? ' term-ko' : '')}><span className="term-ia">⏺</span> {PAS_CONNECTE.test(c.text) ? tr("Claude n’est pas encore connecté à Forge.") : c.text}</div>
      : c.type === 'tool_use' ? <div key={j} className="term-l"><span className="term-ok">⏺</span> <b>{String(c.name).replace(/^mcp__pop__/, '')}</b><span className="term-doux">({court(c.input, 100)})</span></div> : null)}</div>
    case 'user': return <div key={i}>{(Array.isArray(v.message?.content) ? v.message.content : []).filter((c: any) => c.type === 'tool_result').map((c: any, j: number) =>
      <div key={j} className={'term-l ' + (c.is_error ? 'term-ko' : 'term-doux')}>  ⎿  {court(Array.isArray(c.content) ? c.content.map((x: any) => x.text ?? '').join(' ') : c.content)}</div>)}</div>
    case 'result': return <div key={i} className="term-l term-doux">  {v.is_error ? tr("✗ erreur") : '✓'}{v.duration_ms ? ` · ${(v.duration_ms / 1000).toFixed(1)} s` : ''}</div>
    default: return null
  }
}

/** Terminal en direct (#466) : ce qu'on écrit part tout de suite dans Claude Code (tournant dans Forge) ; sa réponse et
 * ses outils s'affichent au fil de l'eau (lecture toutes les 250 ms). */
function TerminalDirect({ a, invoke, onEnvoi }: { a: any; invoke: Invoke; onEnvoi?: (t: string) => void }) {
  const app = useApp()
  const [lignes, setLignes] = useState<string[]>([])
  const [vivant, setVivant] = useState(true)
  const [attend, setAttend] = useState(false)
  const [texte, setTexte] = useState('')
  const pos = useRef(0)
  const corps = useRef<HTMLDivElement>(null)
  useEffect(() => {
    let fini = false
    const lire = async () => {
      try {
        const r = await invoke('direct_lire', { agent: a.id, depuis: pos.current })
        if (fini || !r) { if (!r) setVivant(false); return }
        pos.current = r.suite; setVivant(r.vivant)
        if (r.lignes.length) {
          setLignes(l => [...l, ...r.lignes].slice(-1500))
          // Une consigne envoyée par « Prendre » (#570) arrive comme un message de l'humain : Claude réfléchit.
          for (const x of r.lignes as string[]) {
            if (x.includes('"type":"moi"')) setAttend(true)
            else if (x.includes('"type":"result"') || x.includes('"type":"fin"')) setAttend(false)
          }
        }
      } catch { /* Forge occupé : on relit au prochain tour */ }
    }
    lire(); const t = setInterval(lire, 250)
    return () => { fini = true; clearInterval(t) }
  }, [a.id])
  useEffect(() => { const c = corps.current; if (c) c.scrollTop = c.scrollHeight }, [lignes.length, attend])
  // Claude Code non connecté (#483) : seulement si rien n'a marché depuis le dernier message d'erreur.
  const derniereErreur = lignes.map(l => PAS_CONNECTE.test(l)).lastIndexOf(true)
  const pasConnecte = derniereErreur >= 0 && !lignes.slice(derniereErreur + 1).some(l => l.includes('"type":"result"') && !l.includes('"is_error":true'))
  const relancer = async () => { try { await invoke('direct_relancer', { agent: a.id }); setVivant(true) } catch (er: any) { app.toast(String(er?.message ?? er), true) } }
  const envoyer = async (e: React.FormEvent) => {
    e.preventDefault()
    const t = texte.trim()
    if (!t) return
    try { await invoke('direct_ecrire', { agent: a.id, texte: t }); onEnvoi?.(t); setTexte(''); setAttend(true) } catch (er: any) { app.toast(String(er?.message ?? er), true) }
  }
  return <>
    <div className="term-corps" ref={corps} role="log" aria-live="polite" aria-label={tr("Terminal en direct de {0}", [a.name])}>
      {!lignes.length && <div className="term-l term-doux"><span className="term-etoile">✻</span> {tr("Démarrage de Claude… Écrivez-lui ci-dessous.")}</div>}
      {lignes.map(ligneDirecte)}
      {attend && <div className="term-l term-doux"><span className="term-etoile term-pouls">✻</span> {tr("réfléchit…")}</div>}
      {pasConnecte && <div className="term-l" role="alert" style={{ marginTop: 8 }}>
        <div>{tr("Connectez Claude à Forge, une seule fois : cliquez « Connecter ». Dans la fenêtre qui s’ouvre, choisissez votre compte Claude (ou tapez /login), autorisez dans le navigateur, puis revenez ici et cliquez « Relancer ».")}</div>
        <div className="row" style={{ gap: 8, marginTop: 6, fontFamily: 'Plus Jakarta Sans, Inter, system-ui, sans-serif' }}>
          <button className="btn pri" onClick={() => invoke('connexion_claude').catch((er: any) => app.toast(/not allowed|not found|unknown/i.test(String(er)) ? tr("Mettez Forge à jour (pop-uefn.com/forge).") : String(er), true))}>{tr("Connecter")}</button>
          <button className="btn" onClick={relancer}>{tr("Relancer")}</button>
        </div>
      </div>}
    </div>
    <form className="term-invite" onSubmit={envoyer}>
      <span aria-hidden="true">›</span>
      <input value={texte} maxLength={8000} onChange={e => setTexte(e.target.value)} placeholder={vivant ? tr("Écrire à {0}…", [a.name]) : tr("Claude s’est arrêté : rouvrez-le avec « + Terminal ».")} aria-label={tr("Message à {0}", [a.name])} disabled={!vivant || !app.canEdit} />
    </form>
  </>
}

/** Message à toutes ses IA de la map (#381). */
function Equipe({ mapId }: { mapId: number }) {
  const app = useApp()
  const [texte, setTexte] = useState('')
  const envoyer = async (e: React.FormEvent) => {
    e.preventDefault()
    try { const r = await api.post(`/api/maps/${mapId}/agents/messages`, { body: texte }); setTexte(''); app.toast(tr("Envoyé à {0} IA", [r.agents])) } catch (er: any) { app.toast(er.message, true) }
  }
  return <form className="forge-ligne" onSubmit={envoyer}>
    <input className="field" style={{ flex: 1 }} value={texte} maxLength={4000} placeholder={tr("Écrire à toute l’équipe…")} aria-label={tr("Message à toute l’équipe")} onChange={e => setTexte(e.target.value)} />
    <button className="btn" disabled={!texte.trim()}>{tr("Envoyer à toutes")}</button>
  </form>
}

/** « + Terminal » (#451, #481), en haut à gauche de la page Agents : une ligne par IA connectée à POP (Claude, Codex…).
 * Seules les IA connectées par l'utilisateur y figurent (#495) ; Claude s'ouvre en direct sur le PC quand c'est possible (#501). */
/** « + Terminal » (#600) : chaque terminal est un agent ; un clic sur une IA connectée au compte crée un nouvel agent de
 * cette IA (sa clé, son terminal). Aucune IA connectée : on propose d'en connecter une. */
function PlusTerminal({ iaCompte, mapId, invoke, lance, nouvelAgent, demanderConnexion }: { iaCompte: any[]; mapId: number; invoke?: Invoke; lance: (id: number) => void; nouvelAgent: (nom: string, kind: string) => Promise<void>; demanderConnexion: () => void }) {
  const app = useApp()
  const [ouvert, setOuvert] = useState(false)
  const [claudeCode, setClaudeCode] = useState(false)
  const [occupe, setOccupe] = useState(false)
  const ref = useRef<HTMLDivElement>(null)
  useEffect(() => {
    if (!ouvert) return
    invoke?.('outils_ia').then((l: any[]) => setClaudeCode(!!l?.find(o => o.id === 'claude_code' && o.lancable))).catch(() => setClaudeCode(false))
    const f = (e: MouseEvent) => { if (!ref.current?.contains(e.target as Node)) setOuvert(false) }
    const k = (e: KeyboardEvent) => { if (e.key === 'Escape') setOuvert(false) }
    document.addEventListener('mousedown', f); document.addEventListener('keydown', k)
    return () => { document.removeEventListener('mousedown', f); document.removeEventListener('keydown', k) }
  }, [ouvert])
  // Une ligne par IA, la plus récemment active d'abord.
  const familles: { nom: string; agents: any[] }[] = []
  for (const a of [...iaCompte].sort((x, y) => String(y.last_used).localeCompare(String(x.last_used)))) {
    const f = familles.find(x => x.nom === famille(a))
    if (f) f.agents.push(a); else familles.push({ nom: famille(a), agents: [a] })
  }
  const enDirect = async () => {
    setOccupe(true)
    try {
      lance(await ouvrirClaudeDirect(mapId, app.map?.name ?? '', invoke!))
    } catch (e: any) {
      app.toast(/not allowed|not found|unknown/i.test(String(e?.message ?? e)) ? tr("Mettez Forge à jour (pop-uefn.com/forge) pour ouvrir un terminal en direct.") : (e?.message ?? String(e)), true)
    }
    setOccupe(false)
  }
  const choisir = async (f: { nom: string; agents: any[] }) => {
    setOuvert(false)
    // Claude répond tout de suite (#501) : Forge le lance sur le PC, avec le compte Claude de l'utilisateur, quand Claude
    // Code est installé. Sinon, un nouvel agent de cette IA, avec sa clé : il démarre quand l'IA s'en sert (#600).
    if (f.nom === 'Claude' && invoke && claudeCode) return enDirect()
    setOccupe(true)
    try { await nouvelAgent(f.nom, f.agents[0].kind) } catch (e: any) { app.toast(e?.message ?? String(e), true) }
    setOccupe(false)
  }
  return <div ref={ref} style={{ position: 'relative' }}>
    <button className="btn pri" aria-haspopup="dialog" aria-expanded={ouvert} disabled={occupe} onClick={() => setOuvert(o => !o)}><Plus size={15} strokeWidth={2} />{occupe ? tr("Démarrage…") : tr("Terminal")}</button>
    {ouvert && <div className="term-menu card" role="dialog" aria-label={tr("Ouvrir un terminal")}>
      {familles.length ? <div className="stack" style={{ gap: 4 }}>{familles.map(f => <button key={f.nom} className="term-choix" onClick={() => choisir(f)}>
        <span className="forge-point" style={{ background: f.agents.some(a => actif(a.last_used)) ? 'var(--tg)' : '#6b6b6b' }} aria-hidden="true" />
        <b style={{ fontWeight: 500 }}>{f.nom}</b>
        {f.nom === 'Claude' && invoke && claudeCode && <span className="term-direct">{tr("direct")}</span>}
      </button>)}
</div> : <div className="stack" style={{ gap: 8 }}><p className="small muted" style={{ margin: 0 }}>{tr("Aucune IA connectée à POP : connectez-en une pour créer un agent.")}</p>
        <button className="btn pri" onClick={() => { setOuvert(false); demanderConnexion() }}>{tr("Connecter une IA")}</button></div>}
    </div>}
  </div>
}
