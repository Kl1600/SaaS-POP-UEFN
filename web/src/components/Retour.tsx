import { useState } from 'react'
import { api } from '../api'
import { useApp } from '../state'
import { tr } from '../i18n/t'
import { Modal, STATUS } from './ui'
import { MessageSquarePlus } from '../icons'
import { RACCOURCIS, raccourci } from './ForgeDictee'

// « Faire un retour » (#567) : POP (algorithme local) retrouve les tâches proches ; on complète l'une d'elles ou on en crée une.

type Proche = { id: number; number: number; title: string; status: string; score: number }
type Analyse = { proches: Proche[]; titre: string; peut_creer: boolean }

export function BoutonRetour({ mapId, forge, className = 'btn' }: { mapId: number; forge?: boolean; className?: string }) {
  const app = useApp()
  const [ouvert, setOuvert] = useState(false)
  if (!app.canEdit) return null
  return <>
    <button className={className} onClick={() => setOuvert(true)}><MessageSquarePlus size={15} strokeWidth={1.8} aria-hidden="true" />{tr("Faire un retour")}</button>
    {ouvert && <FenetreRetour mapId={mapId} forge={forge} fermer={() => setOuvert(false)} />}
  </>
}

function FenetreRetour({ mapId, forge, fermer }: { mapId: number; forge?: boolean; fermer: () => void }) {
  const app = useApp()
  const [texte, setTexte] = useState('')
  const [analyse, setAnalyse] = useState<Analyse | null>(null)
  const [titre, setTitre] = useState('')
  const [rouvrir, setRouvrir] = useState<Record<number, boolean>>({})
  const [occupe, setOccupe] = useState(false)
  const [erreur, setErreur] = useState('')
  const chercher = async (e: React.FormEvent) => {
    e.preventDefault()
    if (!texte.trim() || occupe) return
    setOccupe(true); setErreur('')
    try {
      const r = await api.post<Analyse>(`/api/maps/${mapId}/retours/analyse`, { texte })
      setAnalyse(r); setTitre(r.titre)
      setRouvrir(Object.fromEntries(r.proches.filter(p => p.status === 'done').map(p => [p.id, true])))
    } catch (er: any) { setErreur(er.message) }
    setOccupe(false)
  }
  const ajouter = async (p: Proche) => {
    setOccupe(true); setErreur('')
    try {
      await api.post(`/api/tasks/${p.id}/comments`, { body: tr("Retour : {0}", [texte.trim()]) })
      const rouverte = p.status === 'done' && rouvrir[p.id]
      if (rouverte) await api.post(`/api/tasks/${p.id}/status`, { status: 'todo' })
      app.toast(rouverte ? tr("Retour ajouté à #{0}, rouverte.", [p.number]) : tr("Retour ajouté à #{0}.", [p.number]))
      fermer()
    } catch (er: any) { setErreur(er.message); setOccupe(false) }
  }
  const creer = async (e: React.FormEvent) => {
    e.preventDefault()
    if (!titre.trim() || occupe) return
    setOccupe(true); setErreur('')
    try {
      const nom = app.me?.user.name ?? ''
      const r = await api.post<{ number: number }>(`/api/maps/${mapId}/tasks`, {
        title: titre.trim(), tag: 'test', description: tr("Retour de {0} : {1}", [nom, texte.trim()]), origin: 'retour',
      })
      app.toast(tr("Tâche #{0} créée.", [r.number]))
      fermer()
    } catch (er: any) { setErreur(er.message); setOccupe(false) }
  }
  return <Modal onClose={fermer} label={tr("Faire un retour")}>
    <div className="stack">
      <h2 style={{ margin: 0, fontWeight: 400 }}>{tr("Faire un retour")}</h2>
      <form className="stack" onSubmit={chercher}>
        <label className="label">{tr("Qu'avez-vous remarqué ?")}
          <textarea className="field" autoFocus rows={4} maxLength={4000} value={texte} placeholder={tr("Ex. : le saut est trop court pour monter sur les caisses.")}
            onChange={e => { setTexte(e.target.value); setAnalyse(null) }}
            onKeyDown={e => { if (e.key === 'Enter' && (e.ctrlKey || e.metaKey)) chercher(e) }} />
        </label>
        {forge && <span className="small muted">{tr("Vous pouvez aussi dicter : maintenez {0}.", [RACCOURCIS[raccourci()]])}</span>}
        {!analyse && <div className="row" style={{ justifyContent: 'flex-end' }}>
          <button type="button" className="btn" onClick={fermer}>{tr("Annuler")}</button>
          <button className="btn pri" disabled={occupe || !texte.trim()}>{occupe ? tr("Recherche…") : tr("Chercher les tâches proches")}</button>
        </div>}
      </form>
      {analyse && <>
        <section className="stack" style={{ gap: 8 }} aria-label={tr("Tâches qui en parlent déjà")}>
          <b style={{ fontWeight: 500 }}>{analyse.proches.length ? tr("Tâches qui en parlent déjà") : tr("Aucune tâche de la map n'en parle encore.")}</b>
          {analyse.proches.map(p => <div key={p.id} className="li" style={{ gap: 10, flexWrap: 'wrap' }}>
            <span style={{ flex: 1, minWidth: 180, display: 'flex', flexDirection: 'column', lineHeight: 1.35 }}>
              <span>#{p.number} {p.title}</span>
              <span className="small muted">{STATUS[p.status] ?? p.status}</span>
            </span>
            {p.status === 'done' && <label className="small row" style={{ gap: 6 }}>
              <input type="checkbox" checked={!!rouvrir[p.id]} onChange={e => setRouvrir({ ...rouvrir, [p.id]: e.target.checked })} />{tr("Rouvrir")}
            </label>}
            <button className="btn" disabled={occupe} onClick={() => ajouter(p)}>{tr("Ajouter à #{0}", [p.number])}</button>
          </div>)}
        </section>
        {analyse.peut_creer ? <form className="stack" style={{ gap: 8 }} onSubmit={creer}>
          <label className="label">{tr("Ou créer une nouvelle tâche")}
            <input className="field" value={titre} maxLength={140} required onChange={e => setTitre(e.target.value)} />
          </label>
          <div className="row" style={{ justifyContent: 'flex-end' }}>
            <button type="button" className="btn" onClick={fermer}>{tr("Annuler")}</button>
            <button className={analyse.proches.length ? 'btn' : 'btn pri'} disabled={occupe || !titre.trim()}>{tr("Créer la tâche")}</button>
          </div>
        </form> : <p className="small muted" style={{ margin: 0 }}>{tr("Votre rôle ne permet pas de créer une tâche : ajoutez le retour à une tâche existante.")}</p>}
      </>}
      {erreur && <div className="err" role="alert">{erreur}</div>}
    </div>
  </Modal>
}
