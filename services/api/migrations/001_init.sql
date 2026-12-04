create table users (
  id            bigserial primary key,
  email         text not null unique,
  name          text not null default '',
  password_hash text not null,
  role          text not null default 'user' check (role in ('user', 'admin')),
  created_at    timestamptz not null default now()
);

create table sessions (
  token_hash bytea primary key,
  user_id    bigint not null references users (id) on delete cascade,
  client     text not null default 'web', -- 'web' | 'desktop'
  created_at timestamptz not null default now(),
  expires_at timestamptz not null
);
create index sessions_user_idx on sessions (user_id);

-- One row per LLM provider. The admin enables providers, picks the default
-- model, sets the house API key and the prices used to estimate cost.
create table providers (
  name          text primary key,
  enabled       boolean not null default false,
  default_model text not null,
  api_key_enc   bytea,
  key_last4     text not null default '',
  input_price   double precision not null default 0, -- USD per 1M input tokens
  output_price  double precision not null default 0, -- USD per 1M output tokens
  updated_at    timestamptz not null default now()
);
insert into providers (name, enabled, default_model, input_price, output_price) values
  ('anthropic', true,  'claude-opus-5-5', 4, 20),
  ('openai',    false, 'gpt-5-mini',      0, 0),
  ('gemini',    false, 'gemini-2.5-flash', 0, 0);

create table app_settings (
  key   text primary key,
  value text not null
);
insert into app_settings (key, value) values ('default_provider', 'anthropic');

create table user_settings (
  user_id    bigint primary key references users (id) on delete cascade,
  provider   text references providers (name),
  model      text not null default '',
  updated_at timestamptz not null default now()
);

-- Keys users bring themselves (BYOK), encrypted with AES-GCM.
create table user_api_keys (
  user_id    bigint not null references users (id) on delete cascade,
  provider   text not null references providers (name),
  key_enc    bytea not null,
  key_last4  text not null,
  created_at timestamptz not null default now(),
  primary key (user_id, provider)
);

create table usage_events (
  id            bigserial primary key,
  user_id       bigint not null references users (id) on delete cascade,
  provider      text not null,
  model         text not null,
  byok          boolean not null,
  app           text not null default '',
  input_tokens  integer not null,
  output_tokens integer not null,
  cost_usd      double precision not null, -- 0 when the user's own key paid
  latency_ms    integer not null,
  suggestions   integer not null,
  created_at    timestamptz not null default now()
);
create index usage_user_time_idx on usage_events (user_id, created_at);
create index usage_time_idx on usage_events (created_at);

-- Desktop sign-in: the app gets a device code, the user approves the short
-- user code in the browser, the app polls until it receives a session token.
create table device_codes (
  device_code_hash bytea primary key,
  user_code        text not null unique,
  user_id          bigint references users (id) on delete cascade,
  expires_at       timestamptz not null,
  created_at       timestamptz not null default now()
);
