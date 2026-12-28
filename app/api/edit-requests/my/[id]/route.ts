import type { NextRequest } from 'next/server'
import { api } from '@/lib/rust-api'
import { getEditRequestById } from '@/lib/db'

type Context = { params: Promise<{ id: string }> }

const handleGET = api('edit.mine', () => ({ getEditRequestById }))
export const GET = async (request: NextRequest, ctx: Context) => handleGET(request, await ctx.params)
