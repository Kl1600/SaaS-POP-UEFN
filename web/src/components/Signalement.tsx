// « Signaler un problème » (#1343) : un testeur décrit ce qui s'est passé depuis le menu du profil de Forge, avec une
// capture facultative (collée ou jointe) et, s'il le coche, les dernières lignes du journal de Forge. La version, l'écran
// ouvert et la map partent avec. Les administrateurs de POP les lisent dans l'administration du site.
import { useState } from 'react'
import { api } from '../api'
import { useApp } from '../state'
import { tr } from '../i18n/t'
import { ImagePlus, X } from '../icons'
import { Modal } from './ui'

type Invoke = <T = any>(cmd: string, args?: Record<string, unknown>) => Promise<T>

/** Plus grand côté de la capture envoyée : assez pour lire un message d'erreur, sans dépasser la taille admise. */
const COTE_MAX = 1600

/** Réduit l'image (PNG ou JPEG) à 1600 px au plus, en JPEG : une capture d'écran pèse alors moins de 1 Mo. */
function reduire(f: File): Promise<string> {
  return new Promise((ok, ko) => {
    if (!f.type.startsWith('image/')) return ko(new Error(tr("Ce fichier n’est pas une image.")))
    const r = new FileReader()
    r.onerror = () => ko(new Error(tr("Image illisible.")))
    r.onload = () => {
      const img = new Image()
      img.onerror = () => ko(new Error(tr("Image illisible.")))
      img.onload = () => {
        const k = Math.min(1, COTE_MAX / Math.max(img.width, img.height))
        const c = document.createElement('canvas')
        c.width = Math.max(1, Math.round(img.width * k)); c.height = Math.max(1, Math.round(img.height * k))
        const g = c.getContext('2d')
        if (!g) return ko(new Error(tr("Image illisible.")))
        g.fillStyle = '#fff'; g.fillRect(0, 0, c.width, c.height)
        g.drawImage(img, 0, 0, c.width, c.height)
        ok(c.toDataURL('image/jpeg', 0.82))
      }
      img.src = String(r.result)
    }
    r.readAsDataURL(f)
  })
}

export function Signalement({ invoke, version, ecran, onClose }: { invoke?: Invoke; version?: string; ecran: string; onClose: () => void }) {
  const app = useApp()
  const [texte, setTexte] = useState('')
  const [capture, setCapture] = useState<string | null>(null)
  const [journal, setJournal] = useState(true)
  const [occupe, setOccupe] = useState(false)
  const joindre = (f?: File | null) => { if (f) reduire(f).then(setCapture).catch((e: Error) => app.toast(e.message, true)) }
  const envoyer = async () => {
    if (!texte.trim() || occupe) return
    setOccupe(true)
    try {
      const lignes = journal && invoke ? await invoke<string>('journal_dernieres_lignes', { n: 300 }).catch(() => '') : ''
      await api.post('/api/signalements', {
        texte: texte.trim(), capture: capture ?? undefined, journal: lignes || undefined,
        version: version ?? '', ecran, map_id: app.map?.id ?? undefined,
      })
      app.toast(tr("Merci, l’équipe a reçu votre signalement."))
      onClose()
    } catch (e: any) { app.toast(String(e?.message ?? e), true); setOccupe(false) }
  }
  return <Modal onClose={occupe ? () => {} : onClose} label={tr("Signaler un problème")}>
    <form className="stack" onSubmit={e => { e.preventDefault(); envoyer() }}
      onPaste={e => { const f = [...e.clipboardData.files].find(x => x.type.startsWith('image/')); if (f) { e.preventDefault(); joindre(f) } }}>
      <div className="row" style={{ justifyContent: 'space-between' }}>
        <h2 style={{ margin: 0, fontWeight: 500 }}>{tr("Signaler un problème")}</h2>
        <button type="button" className="iconbtn" aria-label={tr("Fermer")} onClick={onClose} disabled={occupe}><X size={18} /></button>
      </div>
      <label className="stack" style={{ gap: 4 }}>
        <span className="small muted">{tr("Ce qui s’est passé, et ce que vous attendiez")}</span>
        <textarea id="signalement-texte" className="field" autoFocus rows={5} maxLength={4000} value={texte} disabled={occupe}
          placeholder={tr("Par exemple : j’ai cliqué sur « Nouvelle session » et l’agent ne répond plus.")}
          onChange={e => setTexte(e.target.value)} onKeyDown={e => { if (e.key === 'Enter' && (e.ctrlKey || e.metaKey)) envoyer() }} />
      </label>
      {capture
        ? <div className="row" style={{ gap: 8, alignItems: 'flex-start' }}>
          <img src={capture} alt={tr("Capture jointe")} style={{ maxHeight: 120, maxWidth: '70%', borderRadius: 8, border: '1px solid var(--border)' }} />
          <button type="button" className="btn" onClick={() => setCapture(null)} disabled={occupe}>{tr("Retirer la capture")}</button>
        </div>
        : <label className="btn" style={{ alignSelf: 'flex-start', cursor: 'pointer' }}>
          <ImagePlus size={16} />{tr("Joindre une capture")}
          <input id="signalement-capture" type="file" accept="image/png,image/jpeg,image/webp" hidden onChange={e => joindre(e.target.files?.[0])} />
        </label>}
      <span className="small muted">{tr("Vous pouvez aussi coller une capture ici (Ctrl+V).")}</span>
      {invoke && <label className="row small" style={{ gap: 8 }}>
        <input id="signalement-journal" type="checkbox" checked={journal} onChange={e => setJournal(e.target.checked)} disabled={occupe} />
        <span>{tr("Joindre les dernières lignes du journal de Forge (sans mot de passe ni jeton)")}</span>
      </label>}
      <span className="small muted">{tr("Envoyé avec : version {0} de Forge, l’écran ouvert et la map.", [version || '?'])}</span>
      <div className="row" style={{ justifyContent: 'flex-end', gap: 8 }}>
        <button type="button" className="btn" onClick={onClose} disabled={occupe}>{tr("Annuler")}</button>
        <button className="btn pri" disabled={!texte.trim() || occupe}>{occupe ? tr("Envoi…") : tr("Envoyer")}</button>
      </div>
    </form>
  </Modal>
}
