/**
 * The members: every account, what it may do, and when it last came by.
 *
 * A ledger rather than a grid of cards: one line each, the name first, the
 * role in its colour, the status as a lamp with its word. Accounts waiting
 * for approval come first, whatever the filters, since they are the ones an
 * administrator has come here for. Several can be changed at once; each is
 * checked on its own, so the last administrator or your own account in a
 * selection is left as it was and said, rather than failing the rest.
 */

import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query'
import { useDeferredValue, useEffect, useMemo, useState } from 'react'
import { Link, useNavigate } from 'react-router'

import { Invitations } from '../../components/account/Invitations'
import { Initial, RoleChip, StatusLamp } from '../../components/account/people'
import { SecretReveal } from '../../components/account/SecretReveal'
import {
  Button,
  Chip,
  DataTable,
  Dialog,
  EmptyState,
  FormField,
  Glyph,
  Input,
  Label,
  Panel,
  Segmented,
  Select,
  Skeleton,
  Spinner,
  TableOptions,
  TBody,
  Td,
  Th,
  THead,
  Tr,
  sortRows,
  useDataTable,
  type Column,
} from '../../components/ui'
import { api, query } from '../../lib/api'
import { dateTime } from '../../lib/format'
import { useAdminI18n } from '../../lib/i18n'
import type { AccountRole, AccountStatus, ListedUser, Me, User, UsersPage } from '../../lib/types'

type RoleFilter = 'all' | AccountRole
type StatusFilter = 'all' | AccountStatus

const ROLES: AccountRole[] = ['member', 'editor', 'admin']

/** The statuses in the order an administrator deals with them: whoever waits first. */
const STATUSES: AccountStatus[] = ['pending', 'active', 'disabled']

export function Users() {
  const { t, locale } = useAdminI18n()
  const navigate = useNavigate()
  const queryClient = useQueryClient()

  const [term, setTerm] = useState('')
  const search = useDeferredValue(term.trim())
  const [role, setRole] = useState<RoleFilter>('all')
  const [status, setStatus] = useState<StatusFilter>('all')
  const [selected, setSelected] = useState<string[]>([])
  // The role to give the selection: chosen here, given by Apply — a select that
  // acted on `change` gave it on a single arrow key, where one moves the choice.
  const [roleChoice, setRoleChoice] = useState('')
  const [creating, setCreating] = useState(false)
  const [deleting, setDeleting] = useState(false)
  const [refused, setRefused] = useState<{ id: string; reason: string }[]>([])

  const me = useQuery({ queryKey: ['me'], queryFn: () => api.get<Me>('/auth/me'), staleTime: 5 * 60_000 })
  const page = useQuery({
    queryKey: ['users', search, role, status],
    queryFn: () => api.get<UsersPage>(`/users${query({ term: search, role, status, limit: 200 })}`),
    placeholderData: (previous) => previous,
  })

  const bulk = useMutation({
    mutationFn: (body: { action: 'role' | 'status' | 'delete'; value?: string }) =>
      api.post<{ done: string[]; refused: { id: string; reason: string }[] }>('/users/bulk', {
        ids: selected,
        ...body,
      }),
    onSuccess: (outcome) => {
      setRefused(outcome.refused)
      setSelected([])
      setRoleChoice('')
      setDeleting(false)
      void queryClient.invalidateQueries({ queryKey: ['users'] })
    },
  })

  const users = page.data?.users ?? []
  // The selection is of what is on screen: an account that a new search or
  // filter took off the page leaves it, so nothing is done to what cannot be
  // seen. Approve, disable, delete and the role all went to every account
  // picked since the page was opened, whether or not the search still showed it.
  const shown = page.data?.users
  useEffect(() => {
    setSelected((current) => {
      const kept = shown ? current.filter((id) => shown.some((user) => user.id === id)) : []
      return kept.length === current.length ? current : kept
    })
  }, [shown])
  const counts = page.data?.counts
  const allShown = users.length > 0 && users.every((u) => selected.includes(u.id))
  const toggle = (id: string) =>
    setSelected((was) => (was.includes(id) ? was.filter((x) => x !== id) : [...was, id]))
  const nameOf = (id: string) => users.find((u) => u.id === id)?.username ?? id

  // The columns, described once for the heads, the cells and the cards. The
  // accounts come in the server's order, those waiting for approval first,
  // until a head is pressed. What a phone can do without — how an account
  // signs in, how many keys it holds — is on the member's own page.
  const columns: Column[] = useMemo(
    () => [
      { id: 'select', label: t.admin.people.selectAll, kind: 'select', always: true, className: 'w-10' },
      { id: 'person', label: t.admin.people.person, kind: 'primary', always: true, sort: 'asc' },
      { id: 'role', label: t.admin.people.role, sort: 'desc' },
      { id: 'status', label: t.admin.people.status, sort: 'asc' },
      { id: 'signsIn', label: t.admin.people.signsIn, from: 'lg', card: false },
      { id: 'lastSeen', label: t.admin.people.lastSeen, sort: 'desc', from: 'md' },
      { id: 'keys', label: t.admin.people.keys, align: 'right', sort: 'desc', from: 'md', card: false },
    ],
    [t],
  )
  const table = useDataTable({ id: 'users', columns })
  const rows = sortRows(
    users,
    table.sort,
    {
      person: (user) => user.displayName || user.username,
      // By rank, not by name: the administrators first, then the editors.
      role: (user) => ROLES.indexOf(user.role),
      status: (user) => STATUSES.indexOf(user.status),
      lastSeen: (user) => (user.lastLoginAt ? Date.parse(user.lastLoginAt) : null),
      keys: (user) => user.keys,
    },
    locale,
  )

  return (
    <div className="mx-auto max-w-6xl">
      <header className="rise mb-8 flex flex-wrap items-end justify-between gap-4">
        <div>
          <Label>{t.places.administration}</Label>
          <h1 className="mt-2 font-display text-3xl font-medium text-bone sm:text-4xl">{t.places.users}</h1>
          <p className="mt-3 max-w-prose text-sm leading-relaxed text-bone-dim">{t.admin.people.lead}</p>
        </div>
        <Button variant="primary" onClick={() => setCreating(true)}>
          <Glyph name="plus" className="size-4" />
          {t.admin.people.create}
        </Button>
      </header>

      <div className="rise mb-6 grid gap-3 sm:grid-cols-3" style={{ animationDelay: '40ms' }}>
        <Figure label={t.admin.people.accounts} value={counts?.total} note={counts ? t.admin.people.viaOidc(counts.oidc) : undefined} />
        <Figure
          label={t.admin.people.pending}
          value={counts?.pending}
          note={counts ? t.admin.people.pendingHint(counts.pending) : undefined}
          tone={counts?.pending ? 'brass' : undefined}
        />
        <Figure label={t.admin.people.admins} value={counts?.admins} />
      </div>

      <div className="rise mb-4 flex flex-wrap items-center gap-3" style={{ animationDelay: '80ms' }}>
        <div className="relative min-w-60 flex-1 sm:max-w-sm">
          <Glyph
            name="search"
            className="pointer-events-none absolute top-1/2 left-3 size-4 -translate-y-1/2 text-bone-faint"
          />
          <Input
            type="search"
            aria-label={t.admin.people.search}
            placeholder={t.admin.people.search}
            value={term}
            onChange={(event) => setTerm(event.target.value)}
            className="pl-9"
          />
        </div>
        <Filter<RoleFilter>
          label={t.admin.people.role}
          value={role}
          onChange={setRole}
          options={[
            { value: 'all', label: t.admin.people.allRoles },
            ...ROLES.map((r) => ({ value: r, label: t.labels.roles[r] })),
          ]}
        />
        <Filter<StatusFilter>
          label={t.admin.people.status}
          value={status}
          onChange={setStatus}
          options={[
            { value: 'all', label: t.admin.people.allStatuses },
            { value: 'active', label: t.labels.statuses.active },
            { value: 'pending', label: t.labels.statuses.pending },
            { value: 'disabled', label: t.labels.statuses.disabled },
          ]}
        />
        {users.length ? (
          <span className="ml-auto">
            <TableOptions table={table} />
          </span>
        ) : null}
      </div>

      {selected.length ? (
        <div
          role="region"
          aria-label={t.admin.people.selected(selected.length)}
          className="fade-in mb-4 flex flex-wrap items-center gap-2 rounded-full border border-vermillion-deep bg-vermillion/[0.07] px-4 py-2"
        >
          <span className="mr-1 text-sm font-medium text-bone">{t.admin.people.selected(selected.length)}</span>
          <Select
            aria-label={t.admin.people.setRole}
            value={roleChoice}
            onChange={(event) => setRoleChoice(event.target.value)}
            className="min-h-9 w-auto py-0 text-body-sm"
          >
            <option value="">{t.admin.people.setRole}</option>
            {ROLES.map((r) => (
              <option key={r} value={r}>
                {t.labels.roles[r]}
              </option>
            ))}
          </Select>
          <Button
            size="sm"
            disabled={!roleChoice || bulk.isPending}
            onClick={() => bulk.mutate({ action: 'role', value: roleChoice })}
          >
            {t.admin.people.apply}
          </Button>
          <Button size="sm" onClick={() => bulk.mutate({ action: 'status', value: 'active' })}>
            {t.admin.people.approve}
          </Button>
          <Button size="sm" onClick={() => bulk.mutate({ action: 'status', value: 'disabled' })}>
            {t.admin.people.disable}
          </Button>
          <Button size="sm" variant="quiet" onClick={() => setSelected([])}>
            {t.admin.people.clear}
          </Button>
          <Button size="sm" variant="danger" className="ml-auto" onClick={() => setDeleting(true)}>
            {t.admin.people.delete}
          </Button>
        </div>
      ) : null}

      {refused.length ? (
        <div role="status" className="fade-in mb-4 rounded-panel border border-brass-deep bg-brass/[0.06] p-4 text-sm">
          <p className="text-bone">{t.admin.people.refused(refused.length)}</p>
          <ul className="mt-1 space-y-0.5 text-bone-dim">
            {refused.map((r) => (
              <li key={r.id}>
                <span className="font-mono text-bone">{nameOf(r.id)}</span> — {r.reason}
              </li>
            ))}
          </ul>
        </div>
      ) : null}

      <Panel label={t.places.users} className="rise" style={{ animationDelay: '120ms' }}>
        {page.isPending ? (
          <div className="space-y-2 p-5">
            {Array.from({ length: 4 }, (_, i) => (
              <Skeleton key={i} className="h-12 w-full" />
            ))}
          </div>
        ) : users.length === 0 ? (
          <EmptyState title={t.admin.people.empty} hint={t.admin.people.emptyHint} />
        ) : (
          // Enter on a row opens the member's page, as the name does.
          <DataTable table={table} label={t.places.users} onOpen={(id) => navigate(`/admin/users/${id}`)}>
            <THead>
              <Th column="select">
                <input
                  type="checkbox"
                  aria-label={t.admin.people.selectAll}
                  checked={allShown}
                  onChange={() => setSelected(allShown ? [] : users.map((u) => u.id))}
                  className="size-4 cursor-pointer accent-vermillion"
                />
              </Th>
              <Th column="person" />
              <Th column="role" />
              <Th column="status" />
              <Th column="signsIn" />
              <Th column="lastSeen" />
              <Th column="keys" />
            </THead>
            <TBody>
              {rows.map((user) => (
                <Row
                  key={user.id}
                  user={user}
                  you={me.data?.user?.id === user.id}
                  selected={selected.includes(user.id)}
                  onToggle={() => toggle(user.id)}
                  onOpen={() => navigate(`/admin/users/${user.id}`)}
                  locale={locale}
                />
              ))}
            </TBody>
          </DataTable>
        )}
      </Panel>

      <Invitations />

      <CreateAccount open={creating} onClose={() => setCreating(false)} />

      <Dialog
        open={deleting}
        title={t.admin.people.deleteTitle(selected.length)}
        onClose={() => setDeleting(false)}
        footer={
          <>
            <Button onClick={() => setDeleting(false)}>{t.account.cancel}</Button>
            <Button variant="danger" disabled={bulk.isPending} onClick={() => bulk.mutate({ action: 'delete' })}>
              {bulk.isPending ? <Spinner className="size-4" /> : null}
              {t.admin.people.deleteConfirm}
            </Button>
          </>
        }
      >
        {t.admin.people.deleteBody}
        {/* Who, by name: a count says how many and not which. */}
        <ul className="mt-3 max-h-32 space-y-0.5 overflow-y-auto font-mono text-xs text-bone">
          {selected.map((id) => (
            <li key={id}>{nameOf(id)}</li>
          ))}
        </ul>
      </Dialog>
    </div>
  )
}

/**
 * One filter: a row of choices where there is room for it, a menu where there
 * is not — four choices in a pill wrap into a shape nobody reads on a phone.
 */
function Filter<T extends string>({
  label,
  value,
  onChange,
  options,
}: {
  label: string
  value: T
  onChange: (next: T) => void
  options: { value: T; label: string }[]
}) {
  return (
    <>
      <Segmented<T> label={label} value={value} onChange={onChange} options={options} className="hidden md:inline-flex" />
      <Select
        aria-label={label}
        value={value}
        onChange={(event) => onChange(event.target.value as T)}
        className="w-auto md:hidden"
      >
        {options.map((option) => (
          <option key={option.value} value={option.value}>
            {option.label}
          </option>
        ))}
      </Select>
    </>
  )
}

function Figure({
  label,
  value,
  note,
  tone,
}: {
  label: string
  value: number | undefined
  note?: string
  tone?: 'brass'
}) {
  const { locale } = useAdminI18n()

  return (
    <div className="rounded-panel border border-rule bg-ink-raised p-4">
      <span className="label">{label}</span>
      <p className="mt-2 flex items-baseline gap-2">
        <span className={tone === 'brass' ? 'font-display text-3xl text-brass' : 'font-display text-3xl text-bone'}>
          {value === undefined ? '—' : value.toLocaleString(locale)}
        </span>
        {note ? <span className="text-sm text-bone-dim">{note}</span> : null}
      </p>
    </div>
  )
}

function Row({
  user,
  you,
  selected,
  onToggle,
  onOpen,
  locale,
}: {
  user: ListedUser
  you: boolean
  selected: boolean
  onToggle: () => void
  onOpen: () => void
  locale: string
}) {
  const { t } = useAdminI18n()
  const name = user.displayName || user.username

  return (
    <Tr row={user.id} className={selected ? 'bg-vermillion/[0.05]' : undefined}>
      <Td column="select">
        <input
          type="checkbox"
          aria-label={t.admin.people.select(name)}
          checked={selected}
          onChange={onToggle}
          className="size-4 cursor-pointer accent-vermillion"
        />
      </Td>
      <Td column="person">
        <div className="flex items-center gap-3">
          <Initial name={name} />
          <div className="min-w-0">
            <Link
              to={`/admin/users/${user.id}`}
              onClick={(event) => {
                event.preventDefault()
                onOpen()
              }}
              className="text-sm font-medium text-bone transition-colors duration-150 hover:text-vermillion"
            >
              {name}
            </Link>
            {you ? <span className="ml-1.5 text-xs text-bone-faint">({t.admin.people.you})</span> : null}
            <p className="truncate font-mono text-xs text-bone-faint">
              {[user.username, user.email].filter(Boolean).join(' · ')}
            </p>
          </div>
        </div>
      </Td>
      <Td column="role">
        <RoleChip role={user.role} />
      </Td>
      <Td column="status">
        <StatusLamp status={user.status} />
      </Td>
      <Td column="signsIn">
        <Chip tone={user.oidcLinked ? 'provider' : 'neutral'}>
          {user.oidcLinked ? t.admin.people.withOidc : t.admin.people.withPassword}
        </Chip>
      </Td>
      <Td column="lastSeen" className="font-mono text-xs text-bone-dim">
        {user.lastLoginAt ? dateTime(user.lastLoginAt, locale) : t.admin.people.never}
      </Td>
      <Td column="keys" className="font-mono text-sm tabular-nums">
        {user.keys}
      </Td>
    </Tr>
  )
}

/** Opening an account by hand: a password given, or one generated to hand over. */
function CreateAccount({ open, onClose }: { open: boolean; onClose: () => void }) {
  const { t } = useAdminI18n()
  const queryClient = useQueryClient()

  const [username, setUsername] = useState('')
  const [displayName, setDisplayName] = useState('')
  const [email, setEmail] = useState('')
  const [role, setRole] = useState<AccountRole>('member')
  const [password, setPassword] = useState('')

  const create = useMutation({
    mutationFn: () =>
      api.post<{ user: User; password?: string }>('/users', {
        username,
        displayName,
        email,
        role,
        password: password || undefined,
      }),
    onSuccess: () => void queryClient.invalidateQueries({ queryKey: ['users'] }),
  })

  const close = () => {
    setUsername('')
    setDisplayName('')
    setEmail('')
    setRole('member')
    setPassword('')
    create.reset()
    onClose()
  }

  return (
    <Dialog
      open={open}
      title={t.admin.people.create}
      onClose={close}
      footer={
        create.isSuccess ? (
          <>
            <Link
              to={`/admin/users/${create.data.user.id}`}
              className="inline-flex min-h-11 items-center gap-1.5 px-3 text-sm text-vermillion hover:text-vermillion-bright"
            >
              {create.data.user.username}
              <Glyph name="chevronRight" className="size-3.5" />
            </Link>
            <Button onClick={close}>{t.account.dismiss}</Button>
          </>
        ) : (
          <>
            <Button onClick={close}>{t.account.cancel}</Button>
            <Button
              type="submit"
              form="create-account"
              variant="primary"
              disabled={!username.trim() || create.isPending || (password !== '' && password.length < 12)}
            >
              {create.isPending ? <Spinner className="size-4" /> : null}
              {t.admin.people.create}
            </Button>
          </>
        )
      }
    >
      {create.isSuccess ? (
        <div className="space-y-4">
          <p className="text-bone">{t.admin.people.opened(create.data.user.displayName || create.data.user.username)}</p>
          {create.data.password ? (
            <SecretReveal title={t.admin.people.generated} secret={create.data.password} />
          ) : null}
        </div>
      ) : (
        <form
          id="create-account"
          className="space-y-4"
          onSubmit={(event) => {
            event.preventDefault()
            create.mutate()
          }}
        >
          <p className="text-xs leading-relaxed text-bone-faint">{t.admin.people.createLead}</p>
          <FormField
            label={t.account.username}
            htmlFor="new-username"
            error={create.isError ? create.error.message : undefined}
          >
            <Input
              id="new-username"
              required
              autoComplete="off"
              maxLength={40}
              value={username}
              onChange={(event) => setUsername(event.target.value)}
              className="font-mono"
            />
          </FormField>
          <FormField label={t.account.displayName} htmlFor="new-display-name">
            <Input id="new-display-name" maxLength={80} value={displayName} onChange={(event) => setDisplayName(event.target.value)} />
          </FormField>
          <FormField label={t.account.email} htmlFor="new-email" hint={t.account.emailHint}>
            <Input id="new-email" type="email" value={email} onChange={(event) => setEmail(event.target.value)} />
          </FormField>
          <div className="space-y-1.5">
            <span className="label block">{t.admin.people.role}</span>
            <Segmented<AccountRole>
              label={t.admin.people.role}
              value={role}
              onChange={setRole}
              options={ROLES.map((r) => ({ value: r, label: t.labels.roles[r] }))}
            />
          </div>
          <FormField label={t.admin.people.passwordOptional} htmlFor="new-password-admin" hint={t.admin.people.passwordGenerate}>
            <Input
              id="new-password-admin"
              type="password"
              autoComplete="new-password"
              minLength={12}
              value={password}
              onChange={(event) => setPassword(event.target.value)}
            />
          </FormField>
        </form>
      )}
    </Dialog>
  )
}
