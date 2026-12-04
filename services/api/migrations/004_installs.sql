-- No user accounts any more: the desktop app registers itself as an
-- anonymous install, and keeps its settings (tone, provider, own key) on the
-- computer. Accounts remain only for the people who run the admin panel.
create table if not exists installs (
  id           bigserial primary key,
  token_hash   bytea not null unique,
  created_at   timestamptz not null default now(),
  last_seen_at timestamptz not null default now()
);

alter table usage_events alter column user_id drop not null;
alter table usage_events add column if not exists install_id bigint references installs (id) on delete cascade;
create index if not exists usage_install_time_idx on usage_events (install_id, created_at);

drop table if exists user_settings;
drop table if exists user_api_keys;
drop table if exists device_codes;
delete from users where role <> 'admin';
