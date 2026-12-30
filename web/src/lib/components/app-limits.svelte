<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<!-- W10: rate limits, login protection and who is locked out. -->
<script lang="ts">
  import Gauge from '@lucide/svelte/icons/gauge';
  import Lock from '@lucide/svelte/icons/lock';
  import LogIn from '@lucide/svelte/icons/log-in';
  import { api, ask, message } from '$lib/api/client';
  import { duration, modeNames, per, type Settings } from '$lib/apps';
  import Button from '$lib/components/ui/button.svelte';
  import ModeChoice from '$lib/components/mode-choice.svelte';
  import Amount from '$lib/components/ui/amount.svelte';
  import Choice from '$lib/components/ui/choice.svelte';
  import Dialog from '$lib/components/ui/dialog.svelte';
  import Field from '$lib/components/ui/field.svelte';
  import Load from '$lib/components/ui/load.svelte';
  import Methods from '$lib/components/ui/methods.svelte';
  import Notice from '$lib/components/ui/notice.svelte';
  import Section from '$lib/components/ui/section.svelte';
  import { Resource } from '$lib/resource.svelte';
  import { session } from '$lib/session.svelte';
  import { n, t } from '$lib/i18n';
  import Say from '$lib/components/say.svelte';

  type Props = { settings: Settings; name: string };
  let { settings = $bindable(), name }: Props = $props();
  type Rate = Settings['rate_limits'][number];
  type Login = Settings['login_protection'][number];

  // Absent while there are none.
  const rates = $derived(settings.rate_limits ?? []);
  const logins = $derived(settings.login_protection ?? []);

  const list = (text: string) => text.split(/[\s,]+/).filter(Boolean);

  let rate = $state<{ index: number; rule: Rate }>();
  const editRate = (index: number, rule: Rate) => {
    const copy = $state.snapshot(rule) as Rate;
    rate = { index, rule: copy };
  };
  const addRate = () =>
    editRate(rates.length, {
      name: '',
      path: '/*',
      methods: [],
      key: 'ip',
      requests: 300,
      seconds: 60,
      mode: 'detect',
      action: 'block',
    });

  function saveRate(event: SubmitEvent) {
    event.preventDefault();
    if (!rate) return;
    const { index, rule } = rate;
    settings.rate_limits ??= [];
    settings.rate_limits[index] = rule;
    rate = undefined;
  }

  let login = $state<{ index: number; rule: Login; statuses: string }>();
  const editLogin = (index: number, rule: Login) => {
    const copy = $state.snapshot(rule) as Login;
    login = {
      index,
      rule: copy,
      statuses: copy.failure_status.join(', '),
    };
  };
  const addLogin = () =>
    editLogin(logins.length, {
      name: 'login',
      path: '/login',
      methods: ['POST'],
      failure_status: [401, 403],
      username_field: null,
      attempts: 5,
      seconds: 600,
      lock_seconds: 900,
      mode: 'detect',
    });

  function saveLogin(event: SubmitEvent) {
    event.preventDefault();
    if (!login) return;
    const { index, rule, statuses } = login;
    rule.failure_status = list(statuses).map(Number);
    rule.username_field ||= null;
    settings.login_protection ??= [];
    settings.login_protection[index] = rule;
    login = undefined;
  }

  const counted = (key: string) => {
    const [, header] = key.split(':');
    return header ? t('per value of the {header} header', { header }) : t('per visitor address');
  };

  const params = $derived({ path: { name } });
  const locks = new Resource(() => ask(api.GET('/api/v1/apps/{name}/locks', { params })));
  let error = $state('');

  async function unlock(id: string) {
    error = '';
    try {
      const path = { name, id };
      await ask(api.POST('/api/v1/apps/{name}/locks/{id}/unlock', { params: { path } }));
    } catch (problem) {
      error = message(problem);
    }
    await locks.refresh();
  }
</script>

{#snippet manage(name: string, edit: () => void, remove: () => void)}
  <div class="flex gap-2">
    <Button variant="outline" aria-label={t('Edit {name}', { name })} onclick={edit}>{t('Edit')}</Button>
    <Button variant="ghost" aria-label={t('Remove {name}', { name })} onclick={remove}>{t('Remove')}</Button>
  </div>
{/snippet}

<Section
  icon={Gauge}
  title={t('Rate limits')}
  about={t('How many requests one visitor may send. Stops scrapers and floods that would slow your application down.')}
>
  {#snippet action()}
    <Button variant="outline" onclick={addRate}>{t('+ Limit')}</Button>
  {/snippet}
  {#if rates.length === 0}
    <p class="text-muted-foreground">
      {t('None yet. Start with 300 requests per minute in Detect mode, and see who would be refused.')}
    </p>
  {:else}
    <ul class="space-y-3">
      {#each rates as item, index (index)}
        <li class="flex flex-wrap items-center gap-3 rounded-control border p-4">
          <div class="min-w-0 flex-1 basis-52">
            <p class="font-semibold wrap-anywhere">
              {item.name}
              <span class="font-normal text-muted-foreground">· {modeNames[item.mode]}</span>
            </p>
            <p class="wrap-anywhere text-muted-foreground">
              <Say
                text={item.action === 'challenge'
                  ? n(item.requests, '1 request per {time}, {counted}, on <code>{path}</code>. Then: browser check.', '{count} requests per {time}, {counted}, on <code>{path}</code>. Then: browser check.')
                  : n(item.requests, '1 request per {time}, {counted}, on <code>{path}</code>. Then: refused.', '{count} requests per {time}, {counted}, on <code>{path}</code>. Then: refused.')}
                values={{ time: per(item.seconds), counted: counted(item.key), path: item.path }}
              />
            </p>
          </div>
          {@render manage(
            item.name,
            () => editRate(index, item),
            () => settings.rate_limits.splice(index, 1),
          )}
        </li>
      {/each}
    </ul>
  {/if}
</Section>

<Section
  icon={LogIn}
  title={t('Login protection')}
  about={t('Locks someone out for a while after too many wrong passwords, so passwords cannot be guessed.')}
>
  {#snippet action()}
    <Button variant="outline" onclick={addLogin}>{t('+ Login page')}</Button>
  {/snippet}
  {#if logins.length === 0}
    <p class="text-muted-foreground">{t('None yet. Add the address that your login form is sent to.')}</p>
  {:else}
    <ul class="space-y-3">
      {#each logins as item, index (index)}
        <li class="flex flex-wrap items-center gap-3 rounded-control border p-4">
          <div class="min-w-0 flex-1 basis-52">
            <p class="font-semibold wrap-anywhere">
              {item.name}
              <span class="font-normal text-muted-foreground">· {modeNames[item.mode]}</span>
            </p>
            <p class="wrap-anywhere text-muted-foreground">
              <Say
                text={n(item.attempts, '1 failed login in {time} on <code>{path}</code>, then locked out for {lock}.', '{count} failed logins in {time} on <code>{path}</code>, then locked out for {lock}.')}
                values={{ time: duration(item.seconds), path: item.path, lock: duration(item.lock_seconds) }}
              />
            </p>
          </div>
          {@render manage(
            item.name,
            () => editLogin(index, item),
            () => settings.login_protection.splice(index, 1),
          )}
        </li>
      {/each}
    </ul>
  {/if}
</Section>

<Section
  icon={Lock}
  title={t('Locked out now')}
  about={t('Visitors who failed to log in too often. The lock ends by itself.')}
>
  {#snippet action()}
    <Button variant="outline" onclick={locks.refresh}>{t('Reload')}</Button>
  {/snippet}
  {#if error}<Notice kind="danger">{error}</Notice>{/if}
  <Load resource={locks}>
    {#snippet children(data)}
      {#if data.length === 0}
        <p class="text-muted-foreground">{t('Nobody is locked out.')}</p>
      {:else}
        <ul class="space-y-3">
          {#each data as lock (lock.id)}
            <li class="flex flex-wrap items-center gap-3">
              <span class="min-w-0 flex-1 basis-52 wrap-anywhere">
                <Say text={t('<code>{address}</code>, account {account}')} values={{ address: lock.address, account: lock.account }} />
                <span class="block text-muted-foreground">
                  {lock.rule}, {n(lock.seconds_left, '1 second left', '{count} seconds left')}
                </span>
              </span>
              {#if session.can('apps:mode')}
                <Button variant="outline" onclick={() => unlock(lock.id)}>{t('Unlock')}</Button>
              {/if}
            </li>
          {/each}
        </ul>
      {/if}
    {/snippet}
  </Load>
</Section>

{#if rate}
  <Dialog title={t('Rate limit')} onclose={() => (rate = undefined)}>
    <form onsubmit={saveRate} class="space-y-5">
      <Field
        label={t('Name')}
        hint={t('Lowercase letters, numbers, and hyphens.')}
        placeholder="general"
        pattern="[a-z0-9\-]+"
        required
        bind:value={rate.rule.name}
      />
      <div class="grid gap-4 sm:grid-cols-2">
        <Field
          label={t('Maximum requests')}
          type="number"
          min="1"
          required
          bind:value={rate.rule.requests}
        />
        <Amount label={t('Within')} kind="time" bind:value={rate.rule.seconds} />
      </div>
      <Field
        label={t('Page')}
        hint={t('/* means every page. /api/* means everything below /api.')}
        pattern="/.*"
        required
        bind:value={rate.rule.path}
      />
      <Methods bind:value={rate.rule.methods} />
      <Field
        label={t('Count per')}
        hint={t('ip counts each visitor address. header:x-api-key counts each value of that header; visitors choose those values themselves, so also add a limit per ip.')}
        required
        bind:value={rate.rule.key}
      />
      <div>
        <p class="mb-1 font-semibold" aria-hidden="true">{t('Over the limit')}</p>
        <div class="flex">
          <Choice
            label={t('Over the limit')}
            options={[
              { value: 'block', label: t('Refuse') },
              { value: 'challenge', label: t('Check the browser') },
            ]}
            bind:value={
              () => rate?.rule.action ?? 'block',
              (value) => {
                if (rate) rate.rule.action = value as Rate['action'];
              }
            }
          />
        </div>
        <p class="mt-1 text-muted-foreground">
          {rate.rule.action === 'challenge'
            ? t('A real browser solves a short calculation and continues. Programs without JavaScript do not.')
            : t('The visitor gets HTTP 429 until the period is over.')}
        </p>
      </div>
      <ModeChoice bind:value={rate.rule.mode} />
      <div class="flex justify-end gap-2">
        <Button variant="outline" onclick={() => (rate = undefined)}>{t('Cancel')}</Button>
        <Button type="submit">{t('Keep')}</Button>
      </div>
    </form>
  </Dialog>
{/if}

{#if login}
  <Dialog title={t('Login protection')} onclose={() => (login = undefined)}>
    <form onsubmit={saveLogin} class="space-y-5">
      <Field
        label={t('Name')}
        hint={t('Lowercase letters, numbers, and hyphens.')}
        pattern="[a-z0-9\-]+"
        required
        bind:value={login.rule.name}
      />
      <Field
        label={t('Address the login form is sent to')}
        hint={t('WordPress uses /wp-login.php, many others /login.')}
        pattern="/.*"
        required
        bind:value={login.rule.path}
      />
      <Methods bind:value={login.rule.methods} />
      <Field
        label={t('Status of a failed login')}
        hint={t('What your application answers to a wrong password, usually 401 or 403. If it answers 200, failures cannot be recognized; use a rate limit instead.')}
        required
        bind:value={login.statuses}
      />
      <Field
        label={t('Field with the user name')}
        hint={t('For example email. Then failures count per address and account. Leave empty to count per address only.')}
        bind:value={
          () => login?.rule.username_field ?? '',
          (value) => login && (login.rule.username_field = value)
        }
      />
      <Field
        label={t('Allowed failures')}
        type="number"
        min="1"
        max="100"
        required
        bind:value={login.rule.attempts}
      />
      <div class="grid gap-4 sm:grid-cols-2">
        <Amount label={t('Within')} kind="time" bind:value={login.rule.seconds} />
        <Amount label={t('Lock out for')} kind="time" bind:value={login.rule.lock_seconds} />
      </div>
      <ModeChoice bind:value={login.rule.mode} />
      <div class="flex justify-end gap-2">
        <Button variant="outline" onclick={() => (login = undefined)}>{t('Cancel')}</Button>
        <Button type="submit">{t('Keep')}</Button>
      </div>
    </form>
  </Dialog>
{/if}
