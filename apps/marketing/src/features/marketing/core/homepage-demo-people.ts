import claude from '@icon/wide-claude.svg?url';
import cursor from '@icon/wide-cursor-ide.svg?url';
import austin from '../../../assets/people/austin-initials.svg?url';
import eric from '../../../assets/people/eric-initials.svg?url';
import gabriel from '../../../assets/people/gabriel-initials.svg?url';
import jacob from '../../../assets/people/jacob-initials.svg?url';
import julia from '../../../assets/people/julia-initials.svg?url';
import macro from '../../../assets/people/macro-agent.svg?url';
import peter from '../../../assets/people/peter-initials.svg?url';
import rahul from '../../../assets/people/rahul-initials.svg?url';
import teo from '../../../assets/people/teo-initials.svg?url';
import wolf from '../../../assets/people/wolf-initials.svg?url';

/** Local participants in the homepage's launch example. */
export const homepagePeople = {
  jacob: {
    name: 'Jacob Brown',
    shortName: 'Jacob',
    initials: 'JB',
    photo: jacob,
  },
  julia: {
    name: 'Julia Wagner',
    shortName: 'Julia',
    initials: 'JW',
    photo: julia,
  },
  gabriel: {
    name: 'Gabriel Bauer',
    shortName: 'Gabriel',
    initials: 'GB',
    photo: gabriel,
  },
  austin: {
    name: 'Austin Baker',
    shortName: 'Austin',
    initials: 'AB',
    photo: austin,
  },
  teo: { name: 'Teo Novak', shortName: 'Teo', initials: 'TN', photo: teo },
  peter: {
    name: 'Peter Clark',
    shortName: 'Peter',
    initials: 'PC',
    photo: peter,
  },
  wolf: {
    name: 'Wolf Meyer',
    shortName: 'Wolf',
    initials: 'WM',
    photo: wolf,
  },
  eric: { name: 'Eric Holm', shortName: 'Eric', initials: 'EH', photo: eric },
  rahul: {
    name: 'Rahul Bose',
    shortName: 'Rahul',
    initials: 'RB',
    photo: rahul,
  },
  macro: { name: 'Rox', shortName: 'Rox', initials: 'M', photo: macro },
  claude: { name: 'Claude', shortName: 'Claude', initials: 'C', photo: claude },
  cursor: { name: 'Cursor', shortName: 'Cursor', initials: 'C', photo: cursor },
} as const;

export type HomepagePersonId = keyof typeof homepagePeople;
