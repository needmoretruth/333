# 333 Privacy Policy

Version: 2026-12-13-v8
Effective: 2026-12-13

This policy covers the services we run for 333: the site the333.dev, also at its onion address; the board where 333 nodes of version 0.10 say where they can be reached; the meeting point at meet.the333.dev; and the 333 nodes we run. The 333 programs run on your own computer, and we receive only what reaches these services.

## 1. Who is responsible, and how to reach us

We are 채주성, one person who runs the333.dev from the Republic of Korea under the trade name NeedMoreTruth (니드모어트루스): the controller (개인정보처리자 under the Personal Information Protection Act, "PIPA") and the person in charge of personal data protection under PIPA Article 31.

Contact: 333@needmoretruth.com, in English or Korean.

## 2. What 333 handles, and why

**Visiting the site.** Each request carries your IP address, the page address and technical details such as the browser type. Cloudflare handles each request to the333.dev to deliver and protect the site; a request to the onion address reaches our server through Tor instead. The site's server answers the request and keeps no record of the visit. To limit how often one address can post to the board, it holds a keyed hash of the address in memory for a minute.

**The board.** A 333 node of version 0.10 can post a statement, signed with its key, that says at which internet address and port it can be reached. With the statement the board keeps the country and the approximate location (whole degrees of latitude and longitude) that Cloudflare gives for the address the post came from; for a statement that names an onion address, it keeps only that the node is reached through Tor. The board shows each statement to anyone, with the node's public key, that address and the country, so that other nodes can connect, and a map shows the places without the addresses. A statement is kept for two rounds of 333 minutes, and the board holds at most 333 statements; an older one goes when a newer one takes its place. An address can identify the person who runs the node.

**The meeting point.** A 333 node can visit the meeting point at meet.the333.dev to find other nodes of its network, and can leave there its signed address record: its name, the IP address and port it can be reached at, the round, and, where it has them, a key for encrypted connections and the services it offers. The meeting point learns the IP address of every visitor. It keeps a record only if the record is signed with the key of the name it gives and gives the address the visit came from, and it hands the newest records of a network to later visitors of that network. Records are held in memory until newer ones take their place or the program restarts.

**Our nodes.** The 333 nodes we run take part in the network like any other node. From the nodes they connect with, and from the DHTs nodes use to find each other, they receive the IP address and port of each node they connect with; name documents (the signed documents that set up a name and its keys) and signed address records, including those other nodes pass on; each round's prayers, by which a node shows it is present; and tags, where a node sends them. They pass these on to other nodes as the 333 protocol has every node do. Each of our nodes keeps in its journal on our server the name documents and the newest address record of each name it follows, with the other records the protocol keeps about that name. Prayers are dropped once their round has closed, and a record that nothing refers to any more is removed. Much of this reaches us from other nodes rather than from the node it is about.

**Tags.** A node can add a tag to its prayers: a place from a fixed list with a number, and a short message made of words from a fixed list, such as FREEDOM or TRUTH. Tags are off until the person running the node turns them on. A tag goes to every node of the network, ours included, and anyone can read it; a message may say something about what its sender believes. To keep that to yourself, leave tags off. Our pages show only how tags are spread over the network.

**The network pages.** The network and status pages of the333.dev, and the data behind them at /api/network, show what our first node knows of each name on the network: the name, when it was made, in how many recent rounds it prayed, whether it is a believer, how it can be reached (directly, through another node, or through Tor), which nodes keep its records in the DHT, and, when a name runs more than one node, a mark that joins its nodes. They show no address. When our server has a location database (DB-IP's IP to City Lite), it looks up on our server the country and the whole degrees of latitude and longitude of each address a node states; the pages then show each name's country and how many nodes are at each place and in each country, and the server keeps the places of the addresses it looked up last.

**Mail.** When you write to 333@needmoretruth.com, we receive your email address and what you write, and keep them while we need them to answer you and deal with the matter.

**Bases.** Where the GDPR applies, showing a statement on the board and handing out a meeting point record rest on carrying out what the node asked for (GDPR Article 6(1)(b)). Everything else in this section, that is delivering and securing the site, visit statistics, running our nodes, the network pages, backups and answering mail, rests on our legitimate interests in running an open network that anyone can join and see (GDPR Article 6(1)(f)). Where a tag reveals a political opinion or a belief, its sender has made it public to the whole network (GDPR Article 9(2)(e)). In Korea, doing what you or your node ask, such as showing a page, keeping a node's record to hand out or answering mail, rests on 개인정보 보호법 제15조 제1항 제4호; running the network, statistics, backups and our pages rest on 제15조 제1항 제6호, and handing to others what nodes make public to the network rests on 제15조 제1항 제6호 with 제17조 제1항 제2호.

**How long.** Each item is kept for the period given with it above; what has no period there is kept while we run these services and it serves the purposes above. When its period ends, an item is deleted from our server, and a copy in a backup goes when that backup is replaced (section 3).

## 3. Providers, and transfers abroad

We entrust the work below to providers outside the Republic of Korea. This is entrustment under PIPA Article 26 and transfer abroad under PIPA Article 28-8.

**Cloudflare, Inc.** delivers and protects the site the333.dev. Items: each request and its answer, with your IP address, and the country and approximate location Cloudflare finds for that address. Country: the United States and the countries where Cloudflare runs data centres. Recipient and contact: Cloudflare, Inc., 101 Townsend St, San Francisco, CA 94107, USA, privacyquestions@cloudflare.com. When and how: with each request, over encrypted connections. Its purpose and period: to deliver and protect the site, for as long as Cloudflare needs for that. Ground: in Korea, 개인정보 보호법 제28조의8 제1항 제3호 가목, processing entrusted to it because delivering the site needs it, this policy being the disclosure that provision asks for; for the European Union, Cloudflare's certification under the EU-U.S. Data Privacy Framework. How to refuse: use the site's onion address, which does not pass through Cloudflare.

**OVH Hosting Inc.** runs the server that holds the records this policy lists. Country: Canada. Recipient and contact: OVH Hosting Inc., 1801 McGill College Avenue, Suite 800, Montréal, Quebec H3A 2N4, Canada, rprp@ovh.ca. When and how: as each record is written, over encrypted connections. Its purpose and period: to run the server, for the periods this policy gives. Ground: in Korea, 개인정보 보호법 제28조의8 제1항 제3호 가목, storage entrusted to it because the service needs it, this policy being the disclosure that provision asks for; for the European Union, the European Commission's adequacy decision for Canada (2002/2/EC). How to refuse: stop using the service; it cannot run without the server.

**Backups.** Encrypted copies of the server's data are kept with **Cloudflare, Inc.**, away from the server, so that the service can be restored after a failure. Country: the United States and the countries where Cloudflare runs data centres; recipient and contact: Cloudflare, Inc., 101 Townsend St, San Francisco, CA 94107, USA, privacyquestions@cloudflare.com; when and how: each time a backup runs, encrypted before it leaves the server; its purpose and period: to keep the copies until newer backups replace them; ground: in Korea, 개인정보 보호법 제28조의8 제1항 제3호 가목, as for the server; for the European Union, Cloudflare's certification under the EU-U.S. Data Privacy Framework; how to refuse: stop using the service. A backup made before you deleted something still holds it until that backup is replaced.

**Visit statistics.** We see visit statistics through Cloudflare's Web Analytics. When you open one of our pages, **Cloudflare, Inc.** adds a measuring script to it (static.cloudflareinsights.com), and your browser sends Cloudflare the page address, roughly how long you stayed, the kind of browser and operating system, and your country. It uses no cookies or browser storage. We see totals, such as the page views of a day, and use them to learn how the service is used and to improve it. Cloudflare does not add the script for visits from the European Union, the EEA and the territories that belong to them, the United Kingdom or Tor, nor where your country cannot be told, so those visits are not measured. Where the GDPR applies to a visit that is measured, this rests on our legitimate interest in learning how the service is used (GDPR Art. 6(1)(f)). Cloudflare's own privacy policy (https://www.cloudflare.com/privacypolicy/) applies to what Cloudflare processes.

**Proton AG**, our mailbox. Items: the email you send to 333@needmoretruth.com. Country: Switzerland. Recipient and contact: Proton AG, Route de la Galaise 32, 1228 Plan-les-Ouates, Geneva, Switzerland, proton.me/support/contact. When and how: when you send it, over an encrypted connection. Its purpose and period: to run the mailbox so that we can answer you, for as long as section 2 gives. Ground: in Korea, 개인정보 보호법 제28조의8 제1항 제3호 가목, storage entrusted to it because answering you needs it; for the European Union, the European Commission's adequacy decision for Switzerland (2000/518/EC). How to refuse: do not send mail.

**Other nodes.** What the board, the meeting point and our nodes hand out, that is board statements with their country, address records, prayers and tags, goes to whoever runs a node of the network or asks for it, in any country, when they ask, over the internet, for their own use of the network, and they keep it as their own programs do. How to refuse: post nothing to the board, set your node not to visit our meeting point, or run your node with a Tor module so that it states only an onion address.

## 4. Your rights, and how to use them

You may ask us to show you the personal data we hold about you, to correct or delete it, or to stop or restrict processing it. **Where we rely on legitimate interests, you may object at any time, on grounds relating to your particular situation;** we then stop, unless we have compelling legitimate grounds that override your interests, rights and freedoms, or need the data for a legal claim. A legal representative may make the same requests for a child under fourteen. Write to 333@needmoretruth.com. Our services do not know who runs a node, so name the node's name or the address your request is about.

You can complain to a data protection authority and go to court. In Korea that is the Personal Information Protection Commission (개인정보보호위원회), and you can also apply to the 개인정보 분쟁조정위원회; in the European Union, the authority where you live, work or where the problem happened.

## 5. Security

Pages are sent over encrypted connections, and backups are encrypted before they leave the server.

## 6. Changes

A new version of this policy is posted on this page with the date it takes effect.
