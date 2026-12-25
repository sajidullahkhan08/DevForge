# 11. Context Update Loop

## 11.1 Purpose

This document defines the self-updating context loop that ensures any AI agent can work on this project with full understanding, regardless of when they start.

## 11.2 Core Principle

**Every change must be documented. Every decision must be recorded. Every AI agent must update context after their work.**

## 11.3 Mandatory Reading Order for AI Agents

Before starting ANY work, an AI agent MUST read these files in order:

1. **PROJECT_CONTEXT.md** - Master context (always first)
2. **01_PROBLEM_STATEMENT.md** - Understand the problem
3. **02_SRS.md** - Understand requirements
4. **03_ARCHITECTURE.md** - Understand architecture
5. **06_IMPROVEMENTS.md** - Understand what to fix
6. **07_ROADMAP.md** - Understand current phase
7. **Relevant module spec** from `08_MODULE_SPECS/`
8. **12_CHANGELOG.md** - Recent changes
9. **13_DECISIONS_LOG.md** - Decisions made

## 11.4 Context Update Protocol

### After Making ANY Change

1. **Update 12_CHANGELOG.md**
   - Add entry with date, author (AI agent), description
   - Include what changed, why, and impact
   - Reference relevant files

2. **Update 13_DECISIONS_LOG.md** (if architectural decision made)
   - Add ADR (Architecture Decision Record)
   - Include context, decision, consequences
   - Reference affected modules

3. **Update Module Spec** (if implementation differs from spec)
   - Update status checkboxes
   - Add implementation notes
   - Note any deviations

4. **Update PROJECT_CONTEXT.md** (if current state changed)
   - Update "Current State" section
   - Update "Next Steps" section
   - Update status checkboxes

5. **Update 07_ROADMAP.md** (if milestone reached)
   - Check off completed tasks
   - Update timeline if needed

### Change Log Entry Format

```markdown
## [Date] - [Brief Description]

**Author**: [AI Agent Name/ID]
**Type**: Feature | Fix | Refactor | Docs | Test
**Module**: [Affected module]

### Changes
- [What was changed]
- [Why it was changed]
- [Impact on other modules]

### Files Modified
- `path/to/file.rs` - [description]
- `path/to/file.md` - [description]

### Verification
- [How the change was verified]
- [Tests added/updated]
```

### Architecture Decision Record Format

```markdown
## ADR-XXX: [Title]

**Date**: [Date]
**Status**: Proposed | Accepted | Deprecated | Superseded
**Deciders**: [Who made the decision]

### Context
[What is the issue being addressed?]

### Decision
[What is the change being proposed?]

### Consequences
[What are the positive and negative consequences?]

### Alternatives Considered
[What other options were considered?]
```

## 11.5 Status Tracking

### Module Status Template

Each module spec has a status section with checkboxes:

```markdown
## Status

- [ ] Types defined
- [ ] Service implemented
- [ ] Tauri commands
- [ ] Frontend integration
- [ ] Tests written
- [ ] Documentation updated
```

### Overall Project Status

Tracked in PROJECT_CONTEXT.md:

```markdown
## 9. Current State

**Status**: [Planning | Phase 1 | Phase 2 | Phase 3 | Phase 4 | Complete]

**Phase**: [Current phase name]

**Last Updated**: [Date]

**Recent Changes**:
- [List of recent changes]

**Next Steps**:
- [List of next steps]

**Blockers**:
- [Any blockers]
```

## 11.6 Context Preservation Rules

### Rule 1: Never Delete Context
- Never delete .md files
- Never remove historical information
- Append to changelog, don't overwrite
- Keep superseded decisions (mark as superseded)

### Rule 2: Always Update Before Committing
- Update context files before every commit
- Ensure context matches code
- No "I'll update later" - update now

### Rule 3: Cross-Reference Everything
- Reference file paths in changelog
- Reference ADR numbers in code comments
- Reference module specs in implementation

### Rule 4: Keep It Current
- Update "Current State" weekly (or after significant work)
- Remove completed items from "Next Steps"
- Add new items as they're discovered

### Rule 5: Be Explicit
- Don't assume context
- Write for someone who has never seen the project
- Include file paths, function names, type names
- Include rationale, not just what

## 11.7 AI Agent Handoff Protocol

### When Starting Work

1. Read PROJECT_CONTEXT.md (mandatory)
2. Read relevant module specs
3. Read recent changelog entries
4. Check for any blockers
5. Understand current phase and next steps

### When Finishing Work

1. Update changelog with changes
2. Update module spec status
3. Update PROJECT_CONTEXT.md current state
4. Update roadmap if milestone reached
5. Commit context files with code changes

### When Blocked

1. Document blocker in PROJECT_CONTEXT.md
2. Add to "Blockers" section
3. Suggest resolution if possible
4. Don't silently fail or skip

## 11.8 Context File Maintenance

### Weekly Review
- Review all context files for accuracy
- Update status checkboxes
- Remove stale information
- Add new discoveries

### Monthly Review
- Review architecture decisions
- Update roadmap timeline
- Assess risk mitigation
- Update success metrics

### Quarterly Review
- Major architecture review
- Technology stack evaluation
- Performance benchmark review
- Security audit

## 11.9 Context File Index

| File | Purpose | Update Frequency |
|---|---|---|
| PROJECT_CONTEXT.md | Master context | After every significant change |
| 01_PROBLEM_STATEMENT.md | Problem definition | Rarely (stable) |
| 02_SRS.md | Requirements | When requirements change |
| 03_ARCHITECTURE.md | Architecture | When architecture changes |
| 04_TECH_STACK.md | Tech stack | When dependencies change |
| 05_DESIGN_DECISIONS.md | Design rationale | When design changes |
| 06_IMPROVEMENTS.md | Weaknesses/improvements | When new issues found |
| 07_ROADMAP.md | Timeline | Weekly |
| 08_MODULE_SPECS/* | Module specs | After module changes |
| 09_TESTING_STRATEGY.md | Testing | When test strategy changes |
| 10_BUILD_DEPLOY.md | Build/deploy | When build process changes |
| 11_CONTEXT_UPDATE_LOOP.md | This file | Rarely (stable) |
| 12_CHANGELOG.md | Change history | After every change |
| 13_DECISIONS_LOG.md | ADRs | When decisions made |
| 14_GLOSSARY.md | Terminology | When new terms added |
| 15_AI_AGENT_GUIDE.md | Agent guide | When process changes |

## 11.10 Automation (Future)

### Planned Automation
- Auto-update changelog from git commits
- Auto-generate module status from tests
- Auto-update roadmap from milestones
- Auto-validate context consistency

### Manual for Now
All context updates are manual until automation is implemented.