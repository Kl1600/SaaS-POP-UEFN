import { useCallback, useEffect, useState } from 'react'
import { AlertTriangle, Archive, Sparkles, X } from '../icons'
import { tr } from '../i18n/t'
import { api } from '../api'
import { useApp, useLoad } from '../state'
import { Layer, Modal } from './ui'
import { useUefnStatus, type NonEnregistre } from '../uefnState'

/** Bandeau des changements non enregistrés ou pas archivés dans Lore (#785), au-delà du seuil (15 min par défaut).
 *  POP n'archive jamais seul : le bouton « Archiver dans Lore » (#994) le fait sur un clic de l'humain. */
export function BandeauNonEnregistre({ u }: { u: NonEnregistre }) {
  const { canEdit } = useApp()
  const [, maj] = useState(0)
  const [ouvert, setOuvert] = useState(false)
  useEffect(() => { const t = setInterval(() => maj(n => n + 1), 30000); return () => clearInterval(t) }, [])
  if (!u || u.age_s == null) return null
  const n = u.count || 0
  if (n === 0 && u.pending_checkin !== true) return null
  const min = Math.floor((u.age_s + (Date.now() - u.lu) / 1000) / 60)
  if (min < u.threshold_min) return null
  return (
    <div className="warn" role="status" style={{ margin: '16px 24px 0', alignItems: 'center' }}>
      <AlertTriangle size={18} />
      <span style={{ flex: 1 }}>
        <b>{n === 0 ? tr("Changements enregistrés mais pas archivés dans Lore depuis {0} min", [min])
          : n === 1 ? tr("1 changement non enregistré depuis {0} min", [min])
          : tr("{0} changements non enregistrés depuis {1} min", [n, min])}</b>{' '}
        {n === 0 ? tr("Archivez-les dans Lore pour que l'équipe les ait.")
          : tr("Enregistrez-les puis archivez-les dans Lore : sinon ils seront perdus à la fermeture d'UEFN.")}
      </span>
      {canEdit && <button className="btn" onClick={() => setOuvert(true)}><Archive size={16} />{tr("Archiver dans Lore")}</button>}
      {ouvert && <ArchiverLore nonEnregistres={n} onClose={() => setOuvert(false)} />}
    </div>
  )
}

/** Message d'archive Lore suggéré par POP (#1044) : résumé du journal UEFN depuis le dernier check-in réussi. */
export type SuggestionLore = { message: string; tasks: number[]; uefn_changes: boolean }

export function useSuggestionLore(mapId?: number) {
  const [s, setS] = useState<SuggestionLore | null>(null)
  const [busy, setBusy] = useState(false)
  const charger = useCallback(async (): Promise<SuggestionLore | null> => {
    if (!mapId) return null
    setBusy(true)
    try { const r: SuggestionLore = await api.get(`/api/maps/${mapId}/uefn/checkin-suggestion`); setS(r); return r }
    catch { return null } finally { setBusy(false) }
  }, [mapId])
  return { s, busy, charger }
}

/** Bouton « Suggérer » : remplace le message par la suggestion à jour. */
export function BoutonSuggerer({ busy, onClick }: { busy: boolean; onClick: () => void }) {
  return <button type="button" className="btn" onClick={onClick} disabled={busy} title={tr("Résumer ce qui a changé depuis le dernier check-in")}>
    <Sparkles size={16} />{tr("Suggérer")}
  </button>
}

/** Phrase sous le champ : d'où vient la suggestion, ou pourquoi il n'y en a pas. */
export function NoteSuggestion({ s }: { s: SuggestionLore | null }) {
  if (!s) return null
  if (!s.message) return <span className="small muted">{s.uefn_changes
    ? tr("Aucune action passée par POP depuis le dernier check-in : les changements ont été faits directement dans UEFN, décrivez-les.")
    : tr("Rien n'a été fait par POP depuis le dernier check-in : aucun message à suggérer.")}</span>
  return <span className="small muted">{tr("Suggéré d'après le journal depuis le dernier check-in ; modifiez-le si besoin.")}
    {s.uefn_changes && <> {tr("Les changements faits directement dans UEFN n'y sont pas.")}</>}</span>
}

/** Fenêtre d'archivage (#994) : enregistre le niveau s'il reste des changements, puis check-in Lore avec le message
 *  (« #n … » ferme la tâche UEFN en cours citée). Mêmes actions journalisées que l'Organiseur. */
function ArchiverLore({ nonEnregistres, onClose }: { nonEnregistres: number; onClose: () => void }) {
  const { map, toast } = useApp()
  const { data: tasks } = useLoad<any[]>(map ? `/api/maps/${map.id}/tasks` : null, [map?.id])
  const [task, setTask] = useState<number | ''>('')
  const [msg, setMsg] = useState('')
  const [busy, setBusy] = useState(false)
  const uefn = (tasks ?? []).filter(t => t.uefn && t.status !== 'done')
  const { s, busy: suggere, charger } = useSuggestionLore(map?.id)
  const suggerer = async (remplacer: boolean) => {
    const r = await charger()
    if (r) setMsg(m => remplacer || !m.trim() ? r.message : m)
  }
  useEffect(() => { suggerer(false) }, [charger]) // eslint-disable-line react-hooks/exhaustive-deps
  // Une seule tâche UEFN en cours citée par le journal : elle est présélectionnée.
  useEffect(() => {
    if (s?.tasks.length === 1 && uefn.some(t => t.number === s.tasks[0])) setTask(t => t || s.tasks[0])
  }, [s, tasks]) // eslint-disable-line react-hooks/exhaustive-deps
  const go = async () => {
    if (!map || !msg.trim()) return
    setBusy(true)
    const post = (action: string, args: any) => api.post(`/api/maps/${map.id}/uefn/action`, { action, args, task: task || null })
    try {
      // UEFN indisponible : l'enregistrement puis l'archivage attendent ensemble et partent dans cet ordre.
      if (nonEnregistres > 0) await post('save_level', {})
      const r = await post('lore_checkin', { message: `${task ? `#${task} ` : ''}${msg.trim()}` })
      toast(r.queued ? (r.message ?? tr("UEFN indisponible : changement mis en attente")) : tr("Archivé dans Lore"))
      onClose()
    } catch (e: any) { toast(e.message, true); setBusy(false) }
  }
  return <Layer><Modal onClose={busy ? () => {} : onClose} label={tr("Archiver dans Lore")}>
    <form className="stack" onSubmit={e => { e.preventDefault(); go() }}>
      <div className="row" style={{ justifyContent: 'space-between' }}>
        <h2 style={{ margin: 0, fontWeight: 500 }}>{tr("Archiver dans Lore")}</h2>
        <button type="button" className="iconbtn" aria-label={tr("Fermer")} onClick={onClose} disabled={busy}><X size={18} /></button>
      </div>
      <div className="warn" role="alert"><AlertTriangle size={18} /><div>
        {tr("Le check-in archive toutes les modifications en attente du projet dans UEFN, y compris celles des autres membres et des IA, en une seule révision.")}
        {nonEnregistres > 0 && <> {tr("Le niveau sera d'abord enregistré.")}</>}
      </div></div>
      <label className="stack" style={{ gap: 4 }}>
        <span className="small muted">{tr("Tâche UEFN (facultatif) : elle passera à « Fait »")}</span>
        <select className="field" value={task} onChange={e => setTask(e.target.value ? Number(e.target.value) : '')}>
          <option value="">{tr("Sans tâche")}</option>
          {uefn.map(t => <option key={t.id} value={t.number}>#{t.number} {t.title}</option>)}
        </select>
      </label>
      <label className="stack" style={{ gap: 4 }}>
        <span className="small muted">{tr("Message Lore")}</span>
        <div className="row" style={{ gap: 8 }}>
          <input className="field" style={{ flex: 1 }} autoFocus value={msg} maxLength={290} onChange={e => setMsg(e.target.value)} placeholder={tr("Ce qui a été fait")} />
          <BoutonSuggerer busy={suggere || busy} onClick={() => suggerer(true)} />
        </div>
        <NoteSuggestion s={s} />
      </label>
      <div className="row" style={{ justifyContent: 'flex-end', gap: 8 }}>
        <button type="button" className="btn" onClick={onClose} disabled={busy}>{tr("Annuler")}</button>
        <button className="btn pri" disabled={!msg.trim() || busy}><Archive size={16} />{busy ? tr("Archivage…") : tr("Archiver dans Lore")}</button>
      </div>
    </form>
  </Modal></Layer>
}

/** Le même bandeau, avec sa propre lecture de l'état du relais (POP Forge). */
export function BandeauNonEnregistreMap() {
  const s = useUefnStatus()
  return <BandeauNonEnregistre u={s.unsaved} />
}
