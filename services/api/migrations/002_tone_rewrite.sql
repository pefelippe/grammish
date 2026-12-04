-- Writing tone per user, and which kind of call each usage row was.
alter table user_settings
  add column tone text not null default 'neutral' check (tone in ('neutral', 'formal', 'casual'));

alter table usage_events
  add column kind text not null default 'check' check (kind in ('check', 'rewrite', 'test'));
