/** What French needs to put a name or a count in a sentence, for both of its dictionaries. */

/**
 * A participle agreed with TMDB's gender: the feminine for 1, the masculine
 * for 2, and the inclusive form for anybody else — non-binary, or unknown.
 */
export const agreed = (gender: number | undefined, feminine: string, masculine: string, both: string) =>
  gender === 1 ? feminine : gender === 2 ? masculine : both

/** Whether French elides the word before this one: "d’AniList", "qu’Alice". */
const elides = (word: string) => /^[aeiouàâéèêîôû]/i.test(word)

/** "de" before a name, elided before a vowel: "de TMDB", "d’AniList". */
export const de = (name: string) => (elides(name) ? `d’${name}` : `de ${name}`)

/** "que" before a name, elided before a vowel: "que TMDB", "qu’AniList". */
export const que = (name: string) => (elides(name) ? `qu’${name}` : `que ${name}`)

/** A label within a sentence, its first letter lowered: "le relais TMDB". */
export const inSentence = (label: string) => label.charAt(0).toLocaleLowerCase('fr') + label.slice(1)
