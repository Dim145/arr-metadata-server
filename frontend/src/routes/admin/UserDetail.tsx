/**
 * One member, as an administrator sees them: their role and status, what
 * they are called, their password, where they are signed in, and their keys.
 *
 * A change to the role or the status is saved as it is made, and the server
 * has the last word: your own account, and the last administrator, are left
 * as they are with the reason said beside the choice.
 *
 * Your own page ends your session where what it does closes them all —
 * closing them, or untying the account from the identity provider — and
 * says so first: this one goes with the rest, and the page used to go on
 * showing the administration to somebody the server no longer knew. Your own
 * password is not given here at all (`OwnPassword`).
 */

import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query'
import { useState } from 'react'
import { Link, useNavigate, useParams } from 'react-router'

import { Initial, RoleChip, StatusLamp } from '../../components/account/people'
import { SecretReveal } from '../../components/account/SecretReveal'
import { useAdminTitle } from '../../components/AdminShell'
import {
  Button,
  Chip,
  Dialog,
  EmptyState,
  FormField,
  Glyph,
  Input,
  Panel,
  PanelHead,
  Segmented,
  Skeleton,
  Spinner,
} from '../../components/ui'
import { describeAgent } from '../../lib/agent'
import { api, segment } from '../../lib/api'
import { dateTime, longDate } from '../../lib/format'
import { useAdminI18n } from '../../lib/i18n'
import { endSession } from '../../lib/session'
import type { AccountRole, AccountStatus, Me, User, UserDetail as Detail } from '../../lib/types'

export function UserDetail() {
  const { id = '' } = useParams()
  const { t, locale } = useAdminI18n()
  const navigate = useNavigate()
  const queryClient = useQueryClient()

  const me = useQuery({ queryKey: ['me'], queryFn: () => api.get<Me>('/auth/me'), staleTime: 5 * 60_000 })
  const detail = useQuery({
    queryKey: ['users', id],
    queryFn: () => api.get<Detail>(`/users/${segment(id)}`),
  })
  useAdminTitle(detail.data?.user.displayName || detail.data?.user.username || null)

  const refresh = () => {
    void queryClient.invalidateQueries({ queryKey: ['users'] })
  }

  const change = useMutation({
    mutationFn: (body: Partial<{ role: AccountRole; status: AccountStatus; displayName: string; email: string }>) =>
      api.patch<User>(`/users/${segment(id)}`, body),
    onSuccess: refresh,
  })
  const remove = useMutation({
    mutationFn: () => api.delete(`/users/${segment(id)}`),
    onSuccess: () => {
      refresh()
      navigate('/admin/users', { replace: true })
    },
  })
  const [deleting, setDeleting] = useState(false)

  if (detail.isPending) {
    return (
      <div className="mx-auto max-w-5xl space-y-4">
        <Skeleton className="h-12 w-72" />
        <Skeleton className="h-64 w-full" />
      </div>
    )
  }
  if (detail.isError) {
    return <EmptyState title={t.places.users} hint={detail.error.message} />
  }

  const { user, keys, sessions } = detail.data
  const name = user.displayName || user.username
  const mine = me.data?.user?.id === user.id
  // Your own name is also the one the administration's side bar shows.
  const saved = mine
    ? () => {
        refresh()
        void queryClient.invalidateQueries({ queryKey: ['me'] })
      }
    : refresh

  return (
    <div className="mx-auto max-w-5xl">
      <Link
        to="/admin/users"
        className="mb-6 inline-flex min-h-11 items-center gap-1.5 text-sm text-bone-dim transition-colors duration-150 hover:text-bone"
      >
        <Glyph name="arrowLeft" className="size-4" />
        {t.admin.people.back}
      </Link>

      <header className="rise mb-8 flex flex-wrap items-center gap-4">
        <Initial name={name} className="size-14 text-2xl" />
        <div className="min-w-0 flex-1">
          <h1 className="font-display text-3xl font-medium text-bone">{name}</h1>
          <p className="mt-1 font-mono text-xs text-bone-faint">
            {[
              user.username,
              user.email,
              t.admin.people.since(longDate(user.createdAt, locale) ?? ''),
            ]
              .filter(Boolean)
              .join(' · ')}
          </p>
        </div>
        <div className="flex items-center gap-3">
          <RoleChip role={user.role} />
          <StatusLamp status={user.status} />
        </div>
      </header>

      <div className="grid items-start gap-6 lg:grid-cols-2">
        <div className="space-y-6">
          <Panel label={t.admin.people.access} className="rise">
            <PanelHead title={t.admin.people.access} />
            <div className="space-y-4 p-5">
              <div className="space-y-1.5">
                <span className="label block">{t.admin.people.role}</span>
                <Segmented<AccountRole>
                  label={t.admin.people.role}
                  value={user.role}
                  disabled={mine || change.isPending}
                  onChange={(role) => change.mutate({ role })}
                  // Saved as it is made: an arrow key reading the options
                  // must not be what makes somebody an administrator.
                  deliberate
                  options={(['member', 'editor', 'admin'] as const).map((r) => ({ value: r, label: t.labels.roles[r] }))}
                />
                <p className="text-xs text-bone-faint">{t.account.roleHints[user.role]}</p>
              </div>
              <div className="space-y-1.5">
                <span className="label block">{t.admin.people.status}</span>
                <Segmented<AccountStatus>
                  label={t.admin.people.status}
                  value={user.status}
                  disabled={mine || change.isPending}
                  onChange={(status) => change.mutate({ status })}
                  deliberate
                  options={(['active', 'pending', 'disabled'] as const).map((s) => ({
                    value: s,
                    label: t.labels.statuses[s],
                  }))}
                />
              </div>
              {mine ? <p className="text-xs text-brass">{t.admin.people.selfNote}</p> : null}
              {change.isError ? (
                <p role="alert" className="flex items-center gap-1.5 text-xs text-status-error">
                  <Glyph name="alert" className="size-3.5" />
                  {change.error.message}
                </p>
              ) : null}
            </div>
          </Panel>

          <ProfileEditor user={user} onSaved={saved} />
          {mine ? <OwnPassword /> : <PasswordReset id={id} />}
          {user.oidcLinked ? <ProviderLink user={user} mine={mine} onChanged={refresh} /> : null}
        </div>

        <div className="space-y-6">
          <SessionsPanel id={id} sessions={sessions} mine={mine} onChanged={refresh} />
          <KeysPanel keys={keys} onChanged={refresh} />

          {mine ? null : (
            <Panel className="rise border-vermillion-deep/60">
              <div className="flex flex-wrap items-center justify-between gap-3 p-5">
                <p className="max-w-prose text-xs leading-relaxed text-bone-faint">{t.admin.people.deleteBody}</p>
                <Button variant="danger" onClick={() => setDeleting(true)}>
                  <Glyph name="trash" className="size-4" />
                  {t.admin.people.delete}
                </Button>
              </div>
            </Panel>
          )}
        </div>
      </div>

      <Dialog
        open={deleting}
        title={t.admin.people.deleteTitle(1)}
        onClose={() => setDeleting(false)}
        footer={
          <>
            <Button onClick={() => setDeleting(false)}>{t.account.cancel}</Button>
            <Button variant="danger" disabled={remove.isPending} onClick={() => remove.mutate()}>
              {remove.isPending ? <Spinner className="size-4" /> : null}
              {t.admin.people.deleteConfirm}
            </Button>
          </>
        }
      >
        {t.admin.people.deleteBody}
        {remove.isError ? (
          <p role="alert" className="mt-2 text-status-error">
            {remove.error.message}
          </p>
        ) : null}
      </Dialog>
    </div>
  )
}

function ProfileEditor({ user, onSaved }: { user: User; onSaved: () => void }) {
  const { t } = useAdminI18n()
  const [displayName, setDisplayName] = useState(user.displayName ?? '')
  const [email, setEmail] = useState(user.email ?? '')

  const save = useMutation({
    mutationFn: () => api.patch<User>(`/users/${encodeURIComponent(user.id)}`, { displayName, email }),
    onSuccess: onSaved,
  })
  const changed = displayName !== (user.displayName ?? '') || email !== (user.email ?? '')

  return (
    <Panel label={t.account.profile} className="rise" style={{ animationDelay: '60ms' }}>
      <PanelHead title={t.account.profile} />
      <form
        className="grid gap-4 p-5"
        onSubmit={(event) => {
          event.preventDefault()
          save.mutate()
        }}
      >
        <FormField label={t.account.displayName} htmlFor="member-name">
          <Input id="member-name" maxLength={80} value={displayName} onChange={(event) => setDisplayName(event.target.value)} />
        </FormField>
        <FormField
          label={t.account.email}
          htmlFor="member-email"
          error={save.isError ? save.error.message : undefined}
        >
          <Input id="member-email" type="email" value={email} onChange={(event) => setEmail(event.target.value)} />
        </FormField>
        <div>
          <Button type="submit" variant="primary" disabled={!changed || save.isPending}>
            {save.isPending ? <Spinner className="size-4" /> : <Glyph name="check" className="size-4" />}
            {t.account.save}
          </Button>
        </div>
      </form>
    </Panel>
  )
}

function PasswordReset({ id }: { id: string }) {
  const { t } = useAdminI18n()
  const [password, setPassword] = useState('')

  const reset = useMutation({
    mutationFn: () =>
      api.post<{ password?: string }>(`/users/${segment(id)}/password`, {
        password: password || undefined,
      }),
    onSuccess: () => setPassword(''),
  })

  return (
    <Panel label={t.admin.people.resetPassword} className="rise" style={{ animationDelay: '100ms' }}>
      <PanelHead title={t.account.password} />
      <form
        className="grid gap-4 p-5"
        onSubmit={(event) => {
          event.preventDefault()
          reset.mutate()
        }}
      >
        <p className="text-xs leading-relaxed text-bone-faint">{t.admin.people.resetBody}</p>
        <FormField
          label={t.admin.people.passwordOptional}
          htmlFor="member-password"
          hint={t.password.rule}
          error={reset.isError ? reset.error.message : undefined}
        >
          <Input
            id="member-password"
            type="password"
            autoComplete="new-password"
            minLength={12}
            value={password}
            onChange={(event) => setPassword(event.target.value)}
          />
        </FormField>
        <div>
          <Button type="submit" disabled={reset.isPending || (password !== '' && password.length < 12)}>
            {reset.isPending ? <Spinner className="size-4" /> : <Glyph name="lock" className="size-4" />}
            {t.admin.people.resetConfirm}
          </Button>
        </div>
        {reset.data?.password ? (
          <SecretReveal title={t.admin.people.resetDone} secret={reset.data.password} onDismiss={() => reset.reset()} />
        ) : null}
      </form>
    </Panel>
  )
}

/**
 * Your own password, which is not given from here. The server refuses it — a
 * session left open must not be enough to lock its owner out — and the page
 * offered it all the same, to answer with that refusal. It is changed from
 * your account page, which asks for the current one first and signs you out
 * everywhere once it is done.
 */
function OwnPassword() {
  const { t } = useAdminI18n()

  return (
    <Panel label={t.account.password} className="rise" style={{ animationDelay: '100ms' }}>
      <PanelHead title={t.account.password} />
      <p className="flex flex-wrap items-center gap-x-3 gap-y-2 p-5 text-sm text-bone-dim">
        {t.admin.people.resetOwn}
        <Link
          to="/admin/account"
          className="inline-flex min-h-11 items-center gap-1.5 text-vermillion transition-colors duration-150 hover:text-vermillion-bright"
        >
          {t.places.account}
          <Glyph name="chevronRight" className="size-3.5" />
        </Link>
      </p>
    </Panel>
  )
}

/**
 * The tie to the identity provider, and the way to undo it — which closes the
 * account's sessions, and on your own account this one with them.
 */
function ProviderLink({ user, mine, onChanged }: { user: User; mine: boolean; onChanged: () => void }) {
  const { t } = useAdminI18n()
  const navigate = useNavigate()
  const queryClient = useQueryClient()
  const [asking, setAsking] = useState(false)

  const unlink = useMutation({
    mutationFn: () => api.delete(`/users/${encodeURIComponent(user.id)}/oidc`),
    onSuccess: () => {
      setAsking(false)
      if (mine) {
        endSession(queryClient)
        navigate('/login', { replace: true })
      } else {
        onChanged()
      }
    },
  })

  return (
    <Panel label={t.admin.people.linked} className="rise" style={{ animationDelay: '120ms' }}>
      <div className="flex flex-wrap items-center justify-between gap-3 p-5">
        <Chip tone="provider">
          <Glyph name="link" className="size-3" />
          {t.admin.people.linked}
        </Chip>
        <Button size="sm" variant="danger" onClick={() => setAsking(true)}>
          {t.admin.people.unlink}
        </Button>
      </div>
      <Dialog
        open={asking}
        title={t.admin.people.unlinkTitle}
        onClose={() => setAsking(false)}
        footer={
          <>
            <Button onClick={() => setAsking(false)}>{t.account.cancel}</Button>
            <Button variant="danger" disabled={unlink.isPending} onClick={() => unlink.mutate()}>
              {unlink.isPending ? <Spinner className="size-4" /> : null}
              {t.admin.people.unlink}
            </Button>
          </>
        }
      >
        <p className="text-sm leading-relaxed text-bone-dim">{t.admin.people.unlinkBody}</p>
        {mine ? <p className="mt-2 text-sm leading-relaxed text-bone">{t.admin.people.unlinkOwn}</p> : null}
        {unlink.isError ? (
          <p role="alert" className="mt-2 text-sm text-status-error">
            {unlink.error.message}
          </p>
        ) : null}
      </Dialog>
    </Panel>
  )
}

/**
 * Where the account is signed in, and the way to close it all. On your own
 * account that is this session too, so it is asked first and then signs you
 * out here, as the way out does.
 */
function SessionsPanel({
  id,
  sessions,
  mine,
  onChanged,
}: {
  id: string
  sessions: Detail['sessions']
  mine: boolean
  onChanged: () => void
}) {
  const { t, locale } = useAdminI18n()
  const navigate = useNavigate()
  const queryClient = useQueryClient()
  const [asking, setAsking] = useState(false)
  const closeAll = useMutation({
    mutationFn: () => api.delete(`/users/${segment(id)}/sessions`),
    onSuccess: () => {
      if (mine) {
        endSession(queryClient)
        navigate('/login', { replace: true })
      } else {
        onChanged()
      }
    },
  })

  return (
    <Panel label={t.account.sessions} className="rise" style={{ animationDelay: '40ms' }}>
      <PanelHead
        title={t.account.sessions}
        action={
          sessions.length ? (
            <Button
              size="sm"
              variant="quiet"
              className="text-vermillion"
              disabled={closeAll.isPending}
              onClick={() => (mine ? setAsking(true) : closeAll.mutate())}
            >
              {t.admin.people.closeSessions}
            </Button>
          ) : null
        }
      />
      {sessions.length ? (
        <ul className="divide-y divide-rule">
          {sessions.map((session) => (
            <li key={session.id} className="px-5 py-3">
              <p className="text-sm text-bone">{describeAgent(session.userAgent) ?? t.account.unknownDevice}</p>
              <p className="font-mono text-xs text-bone-faint">
                {[session.ip, t.account.lastSeen(dateTime(session.lastSeenAt ?? session.createdAt, locale) ?? '')]
                  .filter(Boolean)
                  .join(' · ')}
              </p>
            </li>
          ))}
        </ul>
      ) : (
        <EmptyState size="line" title={t.admin.people.noSessions} />
      )}

      <Dialog
        open={asking}
        title={t.admin.people.closeOwnTitle}
        onClose={() => setAsking(false)}
        footer={
          <>
            <Button onClick={() => setAsking(false)}>{t.account.cancel}</Button>
            <Button variant="danger" disabled={closeAll.isPending} onClick={() => closeAll.mutate()}>
              {closeAll.isPending ? <Spinner className="size-4" /> : null}
              {t.admin.people.closeOwnConfirm}
            </Button>
          </>
        }
      >
        {t.admin.people.closeOwnBody}
        {closeAll.isError ? (
          <p role="alert" className="mt-2 text-status-error">
            {closeAll.error.message}
          </p>
        ) : null}
      </Dialog>
    </Panel>
  )
}

function KeysPanel({ keys, onChanged }: { keys: Detail['keys']; onChanged: () => void }) {
  const { t, locale } = useAdminI18n()
  const [revoking, setRevoking] = useState<{ id: string; name: string } | null>(null)

  const revoke = useMutation({
    mutationFn: (keyId: string) => api.delete(`/clients/${encodeURIComponent(keyId)}`),
    onSuccess: () => {
      setRevoking(null)
      onChanged()
    },
  })

  return (
    <Panel label={t.admin.people.keys} className="rise" style={{ animationDelay: '80ms' }}>
      <PanelHead title={t.admin.people.keys} />
      {keys.length ? (
        <ul className="divide-y divide-rule">
          {keys.map((key) => (
            <li key={key.id} className="flex flex-wrap items-center gap-3 px-5 py-3">
              <div className="min-w-0 flex-1">
                <p className="flex flex-wrap items-center gap-2 text-sm text-bone">
                  {key.name}
                  <span className="font-mono text-xs text-bone-faint">{key.keyPrefix}…</span>
                  {key.scopes
                    .filter((s) => s !== 'read')
                    .map((s) => (
                      <Chip key={s} tone="manual">
                        {t.account.scopes[s] ?? s}
                      </Chip>
                    ))}
                </p>
                <p className="mt-0.5 text-xs text-bone-faint">
                  {key.lastUsedAt ? t.account.used(dateTime(key.lastUsedAt, locale) ?? '') : t.account.neverUsed}
                </p>
              </div>
              <Button size="sm" variant="quiet" className="text-vermillion" onClick={() => setRevoking({ id: key.id, name: key.name })}>
                {t.account.revoke}
              </Button>
            </li>
          ))}
        </ul>
      ) : (
        <EmptyState size="line" title={t.admin.people.noKeys} />
      )}

      <Dialog
        open={revoking !== null}
        title={t.account.revokeTitle(revoking?.name ?? '')}
        onClose={() => setRevoking(null)}
        footer={
          <>
            <Button onClick={() => setRevoking(null)}>{t.account.cancel}</Button>
            <Button variant="danger" disabled={revoke.isPending} onClick={() => revoking && revoke.mutate(revoking.id)}>
              {t.account.revokeConfirm}
            </Button>
          </>
        }
      >
        {t.account.revokeBody}
      </Dialog>
    </Panel>
  )
}
