CREATE TABLE users (
    id TEXT PRIMARY KEY,
    email TEXT NOT NULL UNIQUE,
    password_hash TEXT NOT NULL,
    display_name TEXT NOT NULL,
    created_at TEXT NOT NULL
);

CREATE TABLE projects (
    id TEXT PRIMARY KEY,
    user_id TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    name TEXT NOT NULL,
    description TEXT NOT NULL DEFAULT '',
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);
CREATE INDEX idx_projects_user ON projects(user_id);

CREATE TABLE websites (
    id TEXT PRIMARY KEY,
    project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    title TEXT NOT NULL,
    structure TEXT NOT NULL,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);
CREATE INDEX idx_websites_project ON websites(project_id);

CREATE TABLE templates (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    description TEXT NOT NULL DEFAULT '',
    category TEXT NOT NULL DEFAULT 'general',
    structure TEXT NOT NULL,
    created_at TEXT NOT NULL
);

CREATE TABLE publications (
    id TEXT PRIMARY KEY,
    website_id TEXT NOT NULL UNIQUE REFERENCES websites(id) ON DELETE CASCADE,
    slug TEXT NOT NULL UNIQUE,
    published_at TEXT NOT NULL
);

CREATE TABLE domains (
    id TEXT PRIMARY KEY,
    project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    domain TEXT NOT NULL UNIQUE,
    verified INTEGER NOT NULL DEFAULT 0,
    created_at TEXT NOT NULL
);
CREATE INDEX idx_domains_project ON domains(project_id);

INSERT INTO templates (id, name, description, category, structure, created_at) VALUES (
    'starter-landing',
    'Starter landing page',
    'Header, navigation, intro text, image, call-to-action button and footer',
    'landing',
    '{"version":1,"components":[{"id":"nav-1","type":"navigation","props":{"brand":"My Site","links":[{"label":"Home","href":"#home"},{"label":"Contact","href":"#contact"}]}},{"id":"hdr-1","type":"header","props":{"text":"Welcome to my website","subtitle":"Built with Nova Host Studio"}},{"id":"sec-1","type":"section","props":{"anchor":"home"},"children":[{"id":"txt-1","type":"text","props":{"text":"Tell your visitors what you do.","tag":"p"}},{"id":"img-1","type":"image","props":{"src":"https://placehold.co/800x400","alt":"Placeholder"}},{"id":"btn-1","type":"button","props":{"label":"Get in touch","href":"#contact"}}]},{"id":"sec-2","type":"section","props":{"anchor":"contact"},"children":[{"id":"txt-2","type":"text","props":{"text":"Contact","tag":"h2"}}]},{"id":"ftr-1","type":"footer","props":{"text":"Copyright My Site"}}]}',
    '2026-01-01T00:00:00+00:00'
);
