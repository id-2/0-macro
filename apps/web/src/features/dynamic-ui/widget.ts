import { Col, Row, View } from './core/Layout';
import { Compose, Render } from './render';
import { ViewStateProvider } from './state';
import { BadgeWidget } from './widgets/Badge';
import { ButtonWidget } from './widgets/Button';
import { Callout } from './widgets/Callout';
import { Cards } from './widgets/Cards';
import { ChannelMessage } from './widgets/ChannelMessage';
import { Chart } from './widgets/Chart';
import { Choice } from './widgets/Choice';
import { Code } from './widgets/Code';
import { Details } from './widgets/Details';
import { DiffWidget } from './widgets/Diff';
import { Divider } from './widgets/Divider';
import { Events } from './widgets/Events';
import { Gauge } from './widgets/Gauge';
import { ImageWidget } from './widgets/Image';
import { InputWidget } from './widgets/Input';
import { KeyValue } from './widgets/KeyValue';
import { List } from './widgets/List';
import { Md } from './widgets/Md';
import { Metric } from './widgets/Metric';
import { Progress } from './widgets/Progress';
import { SegmentedBar } from './widgets/SegmentedBar';
import { SelectWidget } from './widgets/Select';
import { SliderWidget } from './widgets/Slider';
import { Sparkline } from './widgets/Sparkline';
import { Steps } from './widgets/Steps';
import { Table } from './widgets/Table';
import { TabsWidget } from './widgets/Tabs';
import { Tags } from './widgets/Tags';
import { Timeline } from './widgets/Timeline';
import { ToggleWidget } from './widgets/Toggle';

/**
 * The public dynamic-ui API: a namespace of composable components plus the two
 * renderers. Consumers either compose primitives directly (`<Widget.Md …/>`)
 * or hand a schema node / view to `<Widget.Render>` / `<Widget.Compose>`.
 */
export const Widget = {
  Render,
  Compose,
  ViewStateProvider,
  View,
  Row,
  Col,
  Md,
  Timeline,
  ChannelMessage,
  List,
  Events,
  Cards,
  Tags,
  Chart,
  Choice,
  Metric,
  Table,
  Progress,
  Gauge,
  Callout,
  Tabs: TabsWidget,
  Details,
  Steps,
  Code,
  Diff: DiffWidget,
  KeyValue,
  Badge: BadgeWidget,
  Divider,
  Button: ButtonWidget,
  Input: InputWidget,
  Select: SelectWidget,
  Toggle: ToggleWidget,
  Slider: SliderWidget,
  Image: ImageWidget,
  SegmentedBar,
  Sparkline,
};
