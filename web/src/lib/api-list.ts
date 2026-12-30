// SPDX-License-Identifier: AGPL-3.0-only
import { t } from './i18n';
/** The addresses in an OpenAPI document, to show them as a list. */
type Json = Record<string, unknown>;

export type Endpoint = {
  key: string;
  method: string;
  path: string;
  /** Absent when a person wrote the document. */
  requests?: number;
  fields: { name: string; place: string; kind: string; required: boolean }[];
};

const METHODS = ['get', 'post', 'put', 'patch', 'delete', 'head', 'options', 'trace'];
const object = (value: unknown): Json =>
  value && typeof value === 'object' && !Array.isArray(value) ? (value as Json) : {};
const list = (value: unknown): unknown[] => (Array.isArray(value) ? value : []);

const kinds: Record<string, string> = {
  string: t('text'),
  integer: t('whole number'),
  number: t('number'),
  boolean: t('yes or no'),
  array: t('list'),
  object: t('group'),
};
const kind = (schema: unknown) => kinds[String(object(schema).type)] ?? t('anything');
const places: Record<string, string> = { path: t('in the address'), query: t('after the ?') };

export function endpoints(document: unknown): Endpoint[] {
  return Object.entries(object(object(document).paths)).flatMap(([path, item]) =>
    Object.entries(object(item))
      .filter(([method]) => METHODS.includes(method))
      .map(([method, value]) => {
        const operation = object(value);
        const parameters = [...list(object(item).parameters), ...list(operation.parameters)]
          .map(object)
          .filter(({ name }) => name)
          .map(({ name, in: place, required, schema }) => ({
            name: String(name),
            place: places[String(place)] ?? t('in the {place}', { place }),
            kind: kind(schema),
            required: required === true,
          }));
        const content = object(object(operation.requestBody).content);
        const body = object(object(content['application/json']).schema);
        const required = list(body.required);
        const fields = Object.entries(object(body.properties)).map(([name, schema]) => ({
          name,
          place: t('in the body'),
          kind: kind(schema),
          required: required.includes(name),
        }));
        const requests = operation['x-observed-requests'];
        return {
          key: `${method} ${path}`,
          method: method.toUpperCase(),
          path,
          requests: typeof requests === 'number' ? requests : undefined,
          fields: [...parameters, ...fields],
        };
      }),
  );
}

/** The same document with only these addresses. */
export function pick(document: unknown, keys: string[]): Json {
  const paths = Object.entries(object(object(document).paths)).flatMap(([path, item]) => {
    const kept = Object.entries(object(item)).filter(
      ([name]) => !METHODS.includes(name) || keys.includes(`${name} ${path}`),
    );
    return kept.some(([name]) => METHODS.includes(name)) ? [[path, Object.fromEntries(kept)]] : [];
  });
  return { ...object(document), paths: Object.fromEntries(paths) };
}
