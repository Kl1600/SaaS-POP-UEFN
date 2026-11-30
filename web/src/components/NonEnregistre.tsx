import { useEffect, useState } from 'react'
import { AlertTriangle } from '../icons'
import { tr } from '../i18n/t'
import { useUefnStatus, type NonEnregistre } from '../uefnState'

/** Bandeau des changements non enregistrés ou pas archivés dans Lore (#785), au-delà du seuil (15 min par défaut).
 *  POP n'enregistre ni n'archive à la place de l'humain : il le prévient seulement. */
export function BandeauNonEnregistre({ u }: { u: NonEnregistre }) {
  const [, maj] = useState(0)
  useEffect(() => { const t = setInterval(() => maj(n => n + 1), 30000); return () => clearInterval(t) }, [])
  if (!u || u.age_s == null) return null
  const n = u.count || 0
  if (n === 0 && u.pending_checkin !== true) return null
  const min = Math.floor((u.age_s + (Date.now() - u.lu) / 1000) / 60)
  if (min < u.threshold_min) return null
  return (
    <div className="warn" role="status" style={{ margin: '16px 24px 0' }}>
      <AlertTriangle size={18} />
      <span style={{ flex: 1 }}>
        <b>{n === 0 ? tr("Changements enregistrés mais pas archivés dans Lore depuis {0} min", [min])
          : n === 1 ? tr("1 changement non enregistré depuis {0} min", [min])
          : tr("{0} changements non enregistrés depuis {1} min", [n, min])}</b>{' '}
        {n === 0 ? tr("Archivez-les dans Lore (check-in dans UEFN) pour que l'équipe les ait.")
          : tr("Enregistrez dans UEFN (Ctrl+S) puis archivez dans Lore : sinon ils seront perdus à la fermeture d'UEFN.")}
      </span>
    </div>
  )
}

/** Le même bandeau, avec sa propre lecture de l'état du relais (POP Forge). */
export function BandeauNonEnregistreMap() {
  const s = useUefnStatus()
  return <BandeauNonEnregistre u={s.unsaved} />
}
