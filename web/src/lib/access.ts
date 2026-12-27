// SPDX-License-Identifier: AGPL-3.0-only
import type { Schemas } from './api/client';

export type Entry = Schemas['AccessEntry'];
export type Kind = 'ip' | 'country' | 'asn';

export const kinds: Record<Kind, { label: string; add: string }> = {
  ip: { label: 'IP list', add: '+ IP/CIDR' },
  country: { label: 'Countries', add: '+ Country' },
  asn: { label: 'ASN', add: '+ ASN' },
};

export const lists: Record<string, { symbol: string; text: string; color: string }> = {
  deny: { symbol: '⊘', text: 'Deny', color: 'text-danger' },
  allow: { symbol: '✓', text: 'Allow', color: 'text-success' },
  only: { symbol: '◉', text: 'Allow only', color: 'text-info' },
};

/** ISO 3166-1. */
const codes = `
  AD AE AF AG AI AL AM AO AQ AR AS AT AU AW AX AZ BA BB BD BE BF BG BH BI BJ BL BM BN BO BQ
  BR BS BT BV BW BY BZ CA CC CD CF CG CH CI CK CL CM CN CO CR CU CV CW CX CY CZ DE DJ DK DM
  DO DZ EC EE EG EH ER ES ET FI FJ FK FM FO FR GA GB GD GE GF GG GH GI GL GM GN GP GQ GR GS
  GT GU GW GY HK HM HN HR HT HU ID IE IL IM IN IO IQ IR IS IT JE JM JO JP KE KG KH KI KM KN
  KP KR KW KY KZ LA LB LC LI LK LR LS LT LU LV LY MA MC MD ME MF MG MH MK ML MM MN MO MP MQ
  MR MS MT MU MV MW MX MY MZ NA NC NE NF NG NI NL NO NP NR NU NZ OM PA PE PF PG PH PK PL PM
  PN PR PS PT PW PY QA RE RO RS RU RW SA SB SC SD SE SG SH SI SJ SK SL SM SN SO SR SS ST SV
  SX SY SZ TC TD TF TG TH TJ TK TL TM TN TO TR TT TV TW TZ UA UG UM US UY UZ VA VC VE VG VI
  VN VU WF WS YE YT ZA ZM ZW
`;
const names = new Intl.DisplayNames('en', { type: 'region' });
export const countries = codes
  .trim()
  .split(/\s+/)
  .map((code) => ({ code, name: names.of(code) ?? code }))
  .sort((a, b) => a.name.localeCompare(b.name, 'en'));

export function valueText({ kind, value }: Pick<Entry, 'kind' | 'value'>): string {
  if (kind === 'asn') return `AS${value}`;
  if (kind !== 'country') return value;
  return `${countries.find(({ code }) => code === value)?.name ?? value} (${value})`;
}
