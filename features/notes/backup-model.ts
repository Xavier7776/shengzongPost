export type TrashEntry={id:string;title:string;folder:string;deleted:string;images:number;revision:number}
export type Snapshot={transfer:string;hash:string;parts:number}
export type Counts={notes:number;trash:number;images:number;versions:number;threads:number}
export const partSize=400000
export const format='zhiyu-backup-1'
export const digestPattern=/^[a-f0-9]{64}$/
