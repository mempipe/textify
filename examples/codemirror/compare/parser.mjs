import {parser as base, Strikethrough, Table, TaskList} from '@lezer/markdown'
export const parser = base.configure([Table, TaskList, Strikethrough])
