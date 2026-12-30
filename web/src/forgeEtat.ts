// État du relais de POP Forge (#586) : Forge renvoie un libellé français (`etat_relais`, forge/src/relay.rs). L'interface
// le compare par code stable, et l'affiche dans la langue de l'interface avec tx(). Les anciennes versions de Forge
// renvoient les mêmes libellés : rien à changer côté Forge.
import { tx } from './i18n/t'

export type EtatRelais = 'connecte' | 'sans_projet' | 'autre_projet' | 'ferme' | 'non_relie' | 'hors_ligne' | 'ailleurs' | 'erreur' | 'inconnu'

/** Code stable d'un libellé d'état renvoyé par Forge. */
export function codeEtat(libelle: string): EtatRelais {
  const l = libelle.trim()
  if (l === 'UEFN connecté') return 'connecte'
  if (l === 'UEFN ouvert sans projet') return 'sans_projet'   // écran d'accueil d'UEFN (#1376)
  if (l === 'UEFN ouvert sur un autre projet') return 'autre_projet'   // projet relié à aucune map (#1379)
  if (l === 'UEFN fermé') return 'ferme'
  if (l === 'UEFN non relié') return 'non_relie'
  if (l.startsWith('relais hors ligne')) return 'hors_ligne'
  if (l.startsWith('relais déjà ouvert')) return 'ailleurs'
  if (l.startsWith('relais en erreur')) return 'erreur'
  return 'inconnu'
}

/** UEFN répond : connecté, sur son accueil ou sur un autre projet. Il n'y a alors rien à lancer. */
export const uefnOuvert = (libelle: string) => ['connecte', 'sans_projet', 'autre_projet'].includes(codeEtat(libelle))

/** Libellé de l'état dans la langue de l'interface. */
export const libelleEtat = (libelle: string) => tx(libelle)
